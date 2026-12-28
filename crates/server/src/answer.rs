//! How a request is read and a refusal is written.

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use hopper_domain::{AgentId, AttachmentId, Refusal, RefusalKind};
use hopper_protocol::{ErrorKind, ErrorResponse};
use hopper_store::StoreError;
use serde::de::DeserializeOwned;

#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    error: ErrorKind,
    message: String,
    /// What went wrong inside. For the log and never for a client.
    reason: Option<String>,
}

/// Travels with a failed answer to the request log.
#[derive(Debug, Clone)]
pub(crate) struct Reason(pub String);

impl ApiError {
    fn new(status: StatusCode, error: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            status,
            error,
            message: message.into(),
            reason: None,
        }
    }

    /// The words of a refusal or of something that does not answer: whoever asked can do something about both. A
    /// failure of Hopper's own comes back as it is.
    pub fn into_words(self) -> Result<String, Self> {
        match self.error {
            ErrorKind::Internal => Err(self),
            _ => Ok(self.message),
        }
    }

    /// What to say of it where nobody asked, and what went wrong inside.
    pub fn told(&self) -> (&str, Option<&str>) {
        (&self.message, self.reason.as_deref())
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The same failure in other words.
    pub fn saying(self, message: String) -> Self {
        Self { message, ..self }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, ErrorKind::Invalid, message)
    }

    pub fn too_large(message: impl Into<String>) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, ErrorKind::Invalid, message)
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, ErrorKind::Unauthorized, message)
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, ErrorKind::Forbidden, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, ErrorKind::NotFound, message)
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            ErrorKind::Unavailable,
            message,
        )
    }

    pub fn wrong_method() -> Self {
        Self::new(
            StatusCode::METHOD_NOT_ALLOWED,
            ErrorKind::Invalid,
            "this route does not take that method",
        )
    }

    pub fn internal(reason: impl Into<String>) -> Self {
        Self {
            reason: Some(reason.into()),
            ..Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorKind::Internal,
                "Hopper failed: its log says why",
            )
        }
    }
}

impl From<Refusal> for ApiError {
    fn from(refusal: Refusal) -> Self {
        let make = match refusal.kind {
            RefusalKind::Invalid => Self::invalid,
            RefusalKind::Forbidden => Self::forbidden,
            RefusalKind::NotFound => Self::not_found,
            RefusalKind::Conflict => {
                |message| Self::new(StatusCode::CONFLICT, ErrorKind::Conflict, message)
            }
        };
        make(refusal.message)
    }
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Refused(refusal) => refusal.into(),
            StoreError::Broken(reason) => Self::internal(reason),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorResponse {
            error: self.error,
            message: self.message,
        };
        let mut response = (self.status, Json(body)).into_response();
        if let Some(reason) = self.reason {
            response.extensions_mut().insert(Reason(reason));
        }
        response
    }
}

/// A JSON body.
pub(crate) struct Body<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        match Json::from_request(request, state).await {
            Ok(Json(body)) => Ok(Self(body)),
            Err(rejection) => {
                let message = match &rejection {
                    JsonRejection::MissingJsonContentType(_) => {
                        "send the body as JSON, with Content-Type: application/json".to_owned()
                    }
                    other => other.body_text(),
                };
                // Well-formed JSON of the wrong shape is a malformed request like any other.
                let status = match rejection.status() {
                    StatusCode::UNPROCESSABLE_ENTITY => StatusCode::BAD_REQUEST,
                    status => status,
                };
                Err(ApiError::new(status, ErrorKind::Invalid, message))
            }
        }
    }
}

/// The part of a URL after `?`.
pub(crate) struct Asked<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for Asked<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        Query::from_request_parts(parts, state)
            .await
            .map(|Query(asked)| Self(asked))
            .map_err(|rejection: QueryRejection| ApiError::invalid(rejection.body_text()))
    }
}

/// An agent's id in a route's path.
pub(crate) struct Which(pub AgentId);

impl<S: Send + Sync> FromRequestParts<S> for Which {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        Path::from_request_parts(parts, state)
            .await
            .map(|Path(agent)| Self(agent))
            .map_err(|_| ApiError::not_found("there is no such agent"))
    }
}

/// A file's id in a route's path.
pub(crate) struct WhichFile(pub AttachmentId);

impl<S: Send + Sync> FromRequestParts<S> for WhichFile {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        Path::from_request_parts(parts, state)
            .await
            .map(|Path(file)| Self(file))
            .map_err(|_| ApiError::not_found("there is no such file"))
    }
}

/// A number in a route's path.
pub(crate) struct Number<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned + Send> FromRequestParts<S> for Number<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        Path::from_request_parts(parts, state)
            .await
            .map(|Path(number)| Self(number))
            .map_err(|_| ApiError::not_found("there is nothing here: that is not a number"))
    }
}
