//! The routes of the weekly mail's settings and its two lists of addresses.

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use super::mail_recipients::{self, List, Recipient, Refusal};
use super::mail_settings::{self, MailChange, MailSettings};
use super::names;
use super::routes::{failed, refused};

/// The settings as stored, with the recipients and those told when the mail is
/// held.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Saved {
    #[serde(flatten)]
    settings: MailSettings,
    recipients: Vec<Recipient>,
    held_recipients: Vec<Recipient>,
}

/// `GET /admin/weekend-post/mail`.
pub async fn read(ctx: Ctx) -> Response {
    let settings = mail_settings::load(ctx.db(), names::in_force(&ctx)).await;
    let recipients = mail_recipients::list(ctx.db(), List::Recipients).await;
    let held = mail_recipients::list(ctx.db(), List::Held).await;
    match (settings, recipients, held) {
        (Ok(settings), Ok(recipients), Ok(held_recipients)) => Json(Saved {
            settings,
            recipients,
            held_recipients,
        })
        .into_response(),
        _ => failed(),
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
    let Ok(settings) = mail_settings::load(ctx.db(), names::in_force(&ctx)).await else {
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

/// What the audit log calls an address of the list.
fn kind(list: List) -> &'static str {
    match list {
        List::Recipients => "recipient",
        List::Held => "held_recipient",
    }
}

/// Says that an address was added to a list or removed from it, and which only
/// by its number: the log holds no address (ADR 0016).
async fn audit(ctx: &Ctx, list: List, change: &str, id: i64) -> Result<(), ()> {
    let kind = kind(list);
    let action = format!("calendar.weekend_post.{kind}_{change}");
    ctx.audit(&action, Some((kind, &id.to_string())), json!({}))
        .await
        .map_err(|_| ())
}

/// The address to add.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Added {
    address: String,
}

/// `POST /admin/weekend-post/mail/recipients`, and `held-recipients` for the
/// other list.
pub async fn add_recipient(
    ctx: Ctx,
    list: List,
    body: Result<Json<Added>, JsonRejection>,
) -> Response {
    let Ok(Json(added)) = body else {
        return refused(StatusCode::BAD_REQUEST, "address_invalid");
    };
    match mail_recipients::add(ctx.db(), list, &added.address).await {
        Ok(Ok(recipient)) => {
            if audit(&ctx, list, "added", recipient.id).await.is_err() {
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

/// `DELETE /admin/weekend-post/mail/recipients/{id}`, and `held-recipients`
/// for the other list.
pub async fn remove_recipient(ctx: Ctx, list: List, id: i64) -> Response {
    match mail_recipients::remove(ctx.db(), list, id).await {
        Ok(true) => {
            if audit(&ctx, list, "removed", id).await.is_err() {
                return failed();
            }
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(false) => refused(StatusCode::NOT_FOUND, "not_found"),
        Err(_) => failed(),
    }
}
