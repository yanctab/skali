//! The routes of the weekend post's settings.

use skali_module_api::axum::body::Bytes;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use super::image;

/// `POST /admin/weekend-post/background`: the picture, as the body.
pub async fn put_background(ctx: Ctx, bytes: Bytes) -> Response {
    let Some(content_type) = image::content_type(&bytes) else {
        return refused(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_image");
    };
    match image::set_background(ctx.db(), content_type, &bytes).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// A refusal the page can explain, as the server answers its own images.
fn refused(status: StatusCode, reason: &str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
