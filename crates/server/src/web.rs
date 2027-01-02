//! The web app, from inside the binary.

use crate::answer::ApiError;
use axum::http::{HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::Embed;
use std::borrow::Cow;

#[derive(Embed)]
#[folder = "../../web/dist"]
struct Files;

/// Shown until the web app is built.
const PLACEHOLDER: &str = "<!doctype html>
<html lang=\"en\">
<meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width\">
<title>Hopper</title>
<h1>Hopper is running</h1>
<p>This build has no web app inside. Build it in <code>web</code>, then build the binary again.</p>
</html>
";

/// Scripts, styles and data come from this server alone, and no other site can frame the page.
const POLICY: &str = "default-src 'self'; img-src 'self' data:; frame-src 'self'; \
    object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// The page that an agent's own one is written into. It may run scripts, and nothing else: it loads nothing, and with an
/// origin of its own it reaches neither the app nor the sign-in. `frame-src` in `POLICY` keeps it from leaving for
/// another site, which its own policy cannot. No policy stops WebRTC, so the page itself takes that away.
const CLOSED_PAGE: &str = "closed-page.html";
const CLOSED_POLICY: &str = "default-src 'none'; script-src 'unsafe-inline'; \
    style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'; \
    frame-ancestors 'self'; sandbox allow-scripts";

/// Anything no route claims. The web app has addresses of its own, and they all get its one page.
pub(crate) async fn serve(method: Method, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") || path.starts_with("agent/") {
        return ApiError::not_found("there is no such route").into_response();
    }
    if !matches!(method, Method::GET | Method::HEAD) {
        return ApiError::wrong_method().into_response();
    }
    if let Some(file) = Files::get(path) {
        // Vite puts a hash of the content into these names.
        let forever = path.starts_with("assets/");
        return page(path, file.data, forever);
    }
    if path.starts_with("assets/") {
        return (StatusCode::NOT_FOUND, "there is no such file").into_response();
    }
    let index = Files::get("index.html").map_or(Cow::Borrowed(PLACEHOLDER.as_bytes()), |f| f.data);
    page("index.html", index, false)
}

fn page(name: &str, data: Cow<'static, [u8]>, forever: bool) -> Response {
    let mime = mime_guess::from_path(name).first_or_octet_stream();
    let mut kind = mime.essence_str().to_owned();
    if mime.type_() == mime_guess::mime::TEXT {
        kind.push_str("; charset=utf-8");
    }
    let kind = HeaderValue::from_str(&kind)
        .unwrap_or(HeaderValue::from_static("application/octet-stream"));
    let keep = if forever {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let policy = if name == CLOSED_PAGE {
        CLOSED_POLICY
    } else {
        POLICY
    };
    let headers = [
        (header::CONTENT_TYPE, kind),
        (header::CACHE_CONTROL, HeaderValue::from_static(keep)),
        (
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(policy),
        ),
    ];
    (headers, data).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy_of(name: &str) -> Vec<String> {
        let answer = page(name, Cow::Borrowed(b""), false);
        let policy = answer.headers()[header::CONTENT_SECURITY_POLICY].to_str();
        policy
            .expect("a policy")
            .split(';')
            .map(|part| part.trim().to_owned())
            .collect()
    }

    #[test]
    fn what_an_agent_made_runs_in_an_origin_of_its_own_and_loads_nothing() {
        let closed = policy_of(CLOSED_PAGE);
        for part in [
            "default-src 'none'",
            "script-src 'unsafe-inline'",
            "frame-ancestors 'self'",
            "sandbox allow-scripts",
        ] {
            assert!(closed.iter().any(|one| one == part), "{part}: {closed:?}");
        }
    }

    #[test]
    fn the_app_runs_no_script_that_is_written_into_it_and_frames_nothing_from_elsewhere() {
        let app = policy_of("index.html");
        assert!(app.iter().any(|one| one == "default-src 'self'"), "{app:?}");
        assert!(app.iter().any(|one| one == "frame-src 'self'"), "{app:?}");
        assert!(!app.iter().any(|one| one.contains("unsafe")), "{app:?}");
    }
}
