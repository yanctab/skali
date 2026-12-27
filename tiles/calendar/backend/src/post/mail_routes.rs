//! The routes of the weekly mail's settings and recipients.

use chrono::Utc;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::Path;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use super::mail::{self, Saw, ToAll};
use super::mail_recipients::{self, Recipient, Refusal};
use super::mail_sendings;
use super::mail_settings::{self, MailChange, MailSettings};
use super::routes::{failed, refused};

/// The settings as stored, with the recipients.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Saved {
    #[serde(flatten)]
    settings: MailSettings,
    recipients: Vec<Recipient>,
}

/// `GET /admin/weekend-post/mail`.
pub async fn read(ctx: Ctx) -> Response {
    let settings = mail_settings::load(ctx.db()).await;
    let recipients = mail_recipients::list(ctx.db()).await;
    match (settings, recipients) {
        (Ok(settings), Ok(recipients)) => Json(Saved {
            settings,
            recipients,
        })
        .into_response(),
        _ => failed(),
    }
}

/// `GET /admin/weekend-post/mail/sendings`: the last scheduled sendings.
pub async fn read_sendings(ctx: Ctx) -> Response {
    match mail_sendings::last(ctx.db()).await {
        Ok(sendings) => Json(json!({ "sendings": sendings })).into_response(),
        Err(_) => failed(),
    }
}

/// `POST /admin/weekend-post/mail/send-to-me`: the coming weekend's post, to
/// the acting admin's own address only.
pub async fn send_to_me(ctx: Ctx) -> Response {
    let Some(own) = ctx.actor().user().map(|user| user.email.clone()) else {
        return failed();
    };
    let send = |mail| async { ctx.mail().send(mail).await };
    match mail::send_now(&ctx, Utc::now(), Some(own), send).await {
        Ok(mail::SentNow { outcome, .. }) => {
            Json(json!({ "result": outcome.result, "reason": outcome.reason })).into_response()
        }
        Err(_) => failed(),
    }
}

/// `GET /admin/weekend-post/mail/send-to-all`: what sending to everyone would
/// do now.
pub async fn read_coming(ctx: Ctx) -> Response {
    match mail::coming(&ctx, Utc::now()).await {
        Ok(coming) => Json(coming).into_response(),
        Err(_) => failed(),
    }
}

/// `POST /admin/weekend-post/mail/send-to-all`: the coming weekend's post to
/// the list, as that weekend's sending.
pub async fn send_to_all(ctx: Ctx, body: Result<Json<Saw>, JsonRejection>) -> Response {
    let Ok(Json(saw)) = body else {
        return refused(StatusCode::BAD_REQUEST, "request_invalid");
    };
    let again = saw.sent_at.is_some();
    let send = |mail| async { ctx.mail().send(mail).await };
    match mail::send_to_all(&ctx, Utc::now(), saw, send).await {
        Ok(ToAll::Refused(why)) => refused(StatusCode::CONFLICT, why),
        Ok(ToAll::Nothing(why)) => Json(json!({ "result": why, "reason": null })).into_response(),
        Ok(ToAll::Sent {
            outcome,
            recipients,
            failed: missed,
        }) => {
            // Numbers only: the log holds no address (ADR 0016)
            let details = json!({
                "recipients": recipients,
                "sent": recipients - missed,
                "failed": missed,
                "again": again,
            });
            let action = "calendar.weekend_post.sent_to_everyone";
            if ctx.audit(action, None, details).await.is_err() {
                return failed();
            }
            Json(json!({ "result": outcome.result, "reason": outcome.reason })).into_response()
        }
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

/// Says that a recipient was added or removed, and which only by its number:
/// the log holds no address (ADR 0016).
async fn audit(ctx: &Ctx, action: &str, id: i64) -> Result<(), ()> {
    ctx.audit(action, Some(("recipient", &id.to_string())), json!({}))
        .await
        .map_err(|_| ())
}

/// The address to add.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Added {
    address: String,
}

/// `POST /admin/weekend-post/mail/recipients`.
pub async fn add_recipient(ctx: Ctx, body: Result<Json<Added>, JsonRejection>) -> Response {
    let Ok(Json(added)) = body else {
        return refused(StatusCode::BAD_REQUEST, "address_invalid");
    };
    match mail_recipients::add(ctx.db(), &added.address).await {
        Ok(Ok(recipient)) => {
            let action = "calendar.weekend_post.recipient_added";
            if audit(&ctx, action, recipient.id).await.is_err() {
                return failed();
            }
            (StatusCode::CREATED, Json(recipient)).into_response()
        }
        Ok(Err(Refusal::Invalid)) => refused(StatusCode::BAD_REQUEST, "address_invalid"),
        Ok(Err(Refusal::Taken)) => refused(StatusCode::CONFLICT, "recipient_taken"),
        Ok(Err(Refusal::Full)) => refused(StatusCode::CONFLICT, "recipients_full"),
        Err(_) => failed(),
    }
}

/// `DELETE /admin/weekend-post/mail/recipients/{id}`.
pub async fn remove_recipient(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match mail_recipients::remove(ctx.db(), id).await {
        Ok(true) => {
            let action = "calendar.weekend_post.recipient_removed";
            if audit(&ctx, action, id).await.is_err() {
                return failed();
            }
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(false) => refused(StatusCode::NOT_FOUND, "not_found"),
        Err(_) => failed(),
    }
}
