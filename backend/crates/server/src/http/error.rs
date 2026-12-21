//! Errors the API answers with: a status and a short machine-readable
//! reason, so the frontend can show the right page.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

#[derive(Debug, PartialEq, Eq)]
pub struct ApiError {
    status: StatusCode,
    reason: &'static str,
}

impl ApiError {
    /// 401: the visitor has to log in.
    pub fn login_required() -> Self {
        ApiError {
            status: StatusCode::UNAUTHORIZED,
            reason: "login_required",
        }
    }

    /// 403: logged in, but not permitted.
    pub fn forbidden() -> Self {
        ApiError {
            status: StatusCode::FORBIDDEN,
            reason: "forbidden",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "reason": self.reason })),
        )
            .into_response()
    }
}
