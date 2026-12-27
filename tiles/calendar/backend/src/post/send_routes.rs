//! The routes of the weekend post mailed from its tile.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use super::hand::{self, Asked, Stop};
use super::mail::SentNow;
use super::routes::{failed, refused};

fn stopped(stop: Stop) -> Response {
    match stop {
        Stop::Refused(status, reason) => refused(status, reason),
        Stop::Failed => failed(),
    }
}

/// `POST /weekend-post/mail/preview`: the mail as it will arrive.
pub async fn preview(ctx: Ctx, body: Result<Json<Asked>, JsonRejection>) -> Response {
    let Ok(Json(asked)) = body else {
        return refused(StatusCode::BAD_REQUEST, "rows_invalid");
    };
    let draft = match hand::draft(&ctx, asked).await {
        Ok(draft) => draft,
        Err(stop) => return stopped(stop),
    };
    let addresses: Vec<&str> = draft
        .recipients
        .iter()
        .map(|recipient| recipient.address.as_str())
        .collect();
    let picture = draft.mail.attachments.first();
    let refusal = draft.refused.as_ref();
    Json(json!({
        "saturday": draft.saturday,
        "sunday": draft.sunday,
        "from": draft.from,
        "recipients": { "count": addresses.len(), "addresses": addresses },
        "subject": draft.mail.subject,
        "text": draft.mail.text,
        "png_base64": picture.map(|picture| STANDARD.encode(&picture.bytes)),
        "picture_refused": refusal.map(|refusal| refusal.reason),
        "picture_refused_game": refusal.and_then(|refusal| refusal.game.as_deref()),
        "picture_refused_side": refusal.and_then(|refusal| refusal.side),
        "picture_refused_row": refusal.and_then(|refusal| refusal.row.as_deref()),
        "no_picture_line": draft.no_picture_line(),
        "checks": draft.checks,
    }))
    .into_response()
}

fn went(sent: SentNow) -> Response {
    let outcome = sent.outcome;
    Json(json!({ "result": outcome.result, "reason": outcome.reason })).into_response()
}

/// `POST /weekend-post/mail/send-to-me`.
pub async fn send_to_me(ctx: Ctx, body: Result<Json<Asked>, JsonRejection>) -> Response {
    let Ok(Json(asked)) = body else {
        return refused(StatusCode::BAD_REQUEST, "rows_invalid");
    };
    let send = |mail| async { ctx.mail().send(mail).await };
    match hand::send_to_me(&ctx, asked, send).await {
        Ok(sent) => went(sent),
        Err(stop) => stopped(stop),
    }
}

/// `POST /weekend-post/mail/send-to-all`.
pub async fn send_to_all(ctx: Ctx, body: Result<Json<Asked>, JsonRejection>) -> Response {
    let Ok(Json(asked)) = body else {
        return refused(StatusCode::BAD_REQUEST, "rows_invalid");
    };
    let send = |mail| async { ctx.mail().send(mail).await };
    match hand::send_to_all(&ctx, asked, send).await {
        Ok(sent) => went(sent),
        Err(stop) => stopped(stop),
    }
}
