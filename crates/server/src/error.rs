use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    pub field: Option<&'static str>,
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self { status, code, message: message.into(), field: None }
    }
    pub fn invalid(field: &'static str, message: impl Into<String>) -> Self {
        Self { field: Some(field), ..Self::new(StatusCode::UNPROCESSABLE_ENTITY, "invalid", message) }
    }
    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", "Nicht gefunden.")
    }
}

impl From<nodus_store::Error> for ApiError {
    fn from(e: nodus_store::Error) -> Self {
        use nodus_store::Error as E;
        match e {
            E::NotFound => Self::not_found(),
            E::Invalid { field, message } => Self { field, ..Self::new(StatusCode::UNPROCESSABLE_ENTITY, "invalid", message) },
            E::Conflict(m) => Self::new(StatusCode::CONFLICT, "conflict", m),
            e => {
                tracing::error!(error = %e, "Anfrage fehlgeschlagen");
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", "Das hat nicht geklappt. Einzelheiten stehen im Protokoll des Containers.")
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({"error": {"code": self.code, "message": self.message, "field": self.field}}))).into_response()
    }
}
