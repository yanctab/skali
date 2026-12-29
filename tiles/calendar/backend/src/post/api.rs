//! The routes of the weekend post's pictures.

use skali_module_api::axum::body::Bytes;
use skali_module_api::axum::extract::rejection::BytesRejection;
use skali_module_api::axum::http::{header, StatusCode};
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use super::{image, routes};

/// `POST /admin/weekend-post/background`: the picture, as the body. The sample
/// is drawn anew on it, when a look is saved.
pub async fn put_background(ctx: Ctx, body: Result<Bytes, BytesRejection>) -> Response {
    let too_large = || refused(StatusCode::PAYLOAD_TOO_LARGE, "image_too_large");
    let bytes = match body {
        Ok(bytes) => bytes,
        // Over the route's limit for a body, which is above the picture's
        Err(rejection) if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return too_large()
        }
        Err(rejection) => return rejection.into_response(),
    };
    if bytes.len() > image::MAX_BYTES {
        return too_large();
    }
    let Some(content_type) = image::content_type(&bytes) else {
        return refused(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_image");
    };
    if image::set_background(ctx.db(), content_type, &bytes)
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    // What kind of picture and how big, never the bytes
    let details = json!({ "content_type": content_type, "size": bytes.len() });
    let action = "calendar.weekend_post.background_set";
    if ctx.audit(action, None, details).await.is_err()
        || routes::redraw_saved_sample(&ctx).await.is_none()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

/// `GET /admin/weekend-post/background`: the stored picture.
pub async fn background(ctx: Ctx) -> Response {
    match image::background(ctx.db()).await {
        Ok(Some(image)) => (
            [
                (header::CONTENT_TYPE, image.content_type.as_str()),
                // The next upload is at the same address
                (header::CACHE_CONTROL, "no-store"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            image.bytes,
        )
            .into_response(),
        // Not an error: a browser would log one for a 404
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /weekend-post/sample`: the stored sample.
pub async fn sample(ctx: Ctx) -> Response {
    match image::sample(ctx.db()).await {
        Ok(Some(image)) => (
            [
                (header::CONTENT_TYPE, image.content_type.as_str()),
                // The next sample is at the same address
                (header::CACHE_CONTROL, "no-cache"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            image.bytes,
        )
            .into_response(),
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// A refusal the page can explain, as the server answers its own images.
fn refused(status: StatusCode, reason: &str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
