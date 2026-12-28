//! Who is asking. The person's key makes links and codes, each signs one browser in, and the browser
//! keeps a cookie.

use crate::answer::{ApiError, Body};
use crate::{App, hosts, now, random, secret};
use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use hopper_domain::sign_in::SignInCode;
use hopper_domain::{Caller, TokenId};
use hopper_protocol::{CodeResponse, LinkResponse, Me, Person, SignIn, SignInByLink};
use hopper_store::{BROWSER_LIFE, Credential, NewToken, TokenKind};
use std::sync::{Arc, OnceLock};

const COOKIE: &str = "hopper_session";

/// Filled in once the server knows who is asking, for the request log.
#[derive(Clone, Default)]
pub(crate) struct Who(pub Arc<OnceLock<String>>);

/// A request with a credential that counts.
pub(crate) struct SignedIn(pub Credential);

fn cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, value)| *name == COOKIE && !value.is_empty())
        .map(|(_, value)| value.to_owned())
}

impl FromRequestParts<App> for SignedIn {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let secret = match parts.headers.get(header::AUTHORIZATION) {
            Some(value) => value
                .to_str()
                .ok()
                .and_then(|v| v.strip_prefix("Bearer "))
                .map(|v| v.trim().to_owned())
                .ok_or_else(|| ApiError::unauthorized("send the key as Authorization: Bearer …"))?,
            None => {
                let secret = cookie(&parts.headers).ok_or_else(|| {
                    ApiError::unauthorized("sign in first: run `hopper web` on the machine")
                })?;
                if !matches!(parts.method, Method::GET | Method::HEAD) {
                    hosts::check_same_origin(&parts.headers)?;
                }
                secret
            }
        };
        let credential = app
            .store(move |store| store.identify(&secret, now()))
            .await?
            .ok_or_else(|| {
                ApiError::unauthorized(
                    "you are not signed in any more: run `hopper web` on the machine",
                )
            })?;
        if let Some(who) = parts.extensions.get::<Who>() {
            let _ = who.0.set(match &credential.caller {
                Caller::Human => "human".to_owned(),
                Caller::Foreman { agent, .. } | Caller::Operator { agent, .. } => agent.to_string(),
            });
        }
        Ok(Self(credential))
    }
}

/// The person, by key or in a browser. Agents have routes of their own.
pub(crate) struct Human(pub Credential);

impl FromRequestParts<App> for Human {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let SignedIn(credential) = SignedIn::from_request_parts(parts, app).await?;
        match credential.caller {
            Caller::Human => Ok(Self(credential)),
            _ => Err(ApiError::forbidden("only the person may use this route")),
        }
    }
}

/// The person by key, which is what the command line has. Only it lets another browser in.
pub(crate) struct ByKey;

impl FromRequestParts<App> for ByKey {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let Human(credential) = Human::from_request_parts(parts, app).await?;
        match credential.kind {
            TokenKind::Key => Ok(Self),
            _ => Err(ApiError::forbidden(
                "only the person's key signs a browser in: run `hopper web` or `hopper code` on the machine",
            )),
        }
    }
}

/// A request that Hopper's own page sent. Checked before the body is read.
pub(crate) struct OwnPage;

impl<S: Send + Sync> FromRequestParts<S> for OwnPage {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        hosts::check_same_origin(&parts.headers).map(|()| Self)
    }
}

pub(crate) async fn make_link(
    State(app): State<App>,
    _: ByKey,
) -> Result<Json<LinkResponse>, ApiError> {
    let secret = secret();
    // Behind a `#`, which a browser sends to nobody, so no proxy has it in its log.
    let path = format!("/sign-in#t={secret}");
    app.store(move |store| {
        let link = NewToken {
            id: TokenId::mint(random()),
            secret: &secret,
        };
        store.add_link(&link, now())
    })
    .await?;
    Ok(Json(LinkResponse { path }))
}

pub(crate) async fn make_code(
    State(app): State<App>,
    _: ByKey,
) -> Result<Json<CodeResponse>, ApiError> {
    let code = SignInCode::mint(random());
    let kept = code.clone();
    app.store(move |store| {
        let link = NewToken {
            id: TokenId::mint(random()),
            secret: &secret(),
        };
        store.add_code(&link, &kept, now())
    })
    .await?;
    Ok(Json(CodeResponse { code }))
}

/// Signs the browser in that sends the open code. Another site's page must not get here: it could not read the answer,
/// but its wrong tries would end the code.
pub(crate) async fn use_code(
    State(app): State<App>,
    _: OwnPage,
    headers: HeaderMap,
    Body(wanted): Body<SignIn>,
) -> Result<Response, ApiError> {
    let code = SignInCode::parse(&wanted.code)?;
    let browser = secret();
    let value = browser.clone();
    app.store(move |store| {
        let browser = NewToken {
            id: TokenId::mint(random()),
            secret: &browser,
        };
        store.use_code(&code, &browser, now())
    })
    .await?;
    let cookie = set_cookie(&headers, &value, BROWSER_LIFE / 1000);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

/// Signs the browser in that Hopper's page runs in, once a link opened it. Opening the link alone uses nothing up, so a
/// program that only looks at it does no harm. Nobody guesses a link, so it does not matter which page sends it.
pub(crate) async fn use_link(
    State(app): State<App>,
    headers: HeaderMap,
    Body(link): Body<SignInByLink>,
) -> Result<Response, ApiError> {
    let browser = secret();
    let value = browser.clone();
    app.store(move |store| {
        let browser = NewToken {
            id: TokenId::mint(random()),
            secret: &browser,
        };
        store.use_link(&link.token, &browser, now())
    })
    .await?;
    let cookie = set_cookie(&headers, &value, BROWSER_LIFE / 1000);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

fn set_cookie(headers: &HeaderMap, value: &str, seconds: i64) -> String {
    // The page's own address says how the browser came, also when a proxy that speaks HTTPS to it says nothing. Then
    // the cookie never travels without it.
    let says = |name: &str, start: &[u8]| {
        let value = headers.get(name).map(HeaderValue::as_bytes);
        value.is_some_and(|value| value.starts_with(start))
    };
    let https = says("origin", b"https://") || says("x-forwarded-proto", b"https");
    let secure = if https { "; Secure" } else { "" };
    format!("{COOKIE}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={seconds}{secure}")
}

pub(crate) async fn me(Human(_): Human) -> Json<Me> {
    Json(Me {
        person: Person::Human,
    })
}

pub(crate) async fn sign_out(
    State(app): State<App>,
    Human(credential): Human,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if credential.kind != TokenKind::Browser {
        return Err(ApiError::forbidden(
            "only a browser signs out: to end everything, replace the key file and restart",
        ));
    }
    app.store(move |store| store.end_token(&credential.token, now()))
        .await?;
    app.signed_out.send_modify(|n| *n += 1);
    let gone = [(header::SET_COOKIE, set_cookie(&headers, "", 0))];
    Ok((StatusCode::NO_CONTENT, gone).into_response())
}
