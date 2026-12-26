//! The routes of the weekly mail's settings.

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use super::mail_settings::{self, MailChange};
use super::routes::{failed, refused};

/// `GET /admin/weekend-post/mail`.
pub async fn read(ctx: Ctx) -> Response {
    match mail_settings::load(ctx.db()).await {
        Ok(settings) => Json(settings).into_response(),
        Err(_) => failed(),
    }
}

/// `PUT /admin/weekend-post/mail`.
pub async fn put(ctx: Ctx, body: Result<Json<MailChange>, JsonRejection>) -> Response {
    let Ok(Json(change)) = body else {
        return refused(StatusCode::BAD_REQUEST, "settings_invalid");
    };
    if let Some(reason) = change.refusal() {
        return refused(StatusCode::BAD_REQUEST, reason);
    }
    if mail_settings::save(ctx.db(), &change).await.is_err() {
        return failed();
    }
    let Ok(settings) = mail_settings::load(ctx.db()).await else {
        return failed();
    };
    // Not the subject: it is free text, and the log holds no addresses
    let details = json!({ "enabled": settings.enabled, "weekday": settings.weekday });
    let action = "calendar.weekend_post.mail_settings_updated";
    if ctx.audit(action, None, details).await.is_err() {
        return failed();
    }
    Json(settings).into_response()
}
