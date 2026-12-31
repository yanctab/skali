//! The routes of the weekend post mailed from its tile.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::Utc;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use super::hand::{self, Asked, Stop, ToEveryone};
use super::mail_sendings::{self, Outcome};
use super::names;
use super::routes::{failed, refused};
use crate::zone;

fn stopped(stop: Stop) -> Response {
    match stop {
        Stop::Refused(status, reason, _) => refused(status, reason),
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
        "picture_refused_game": refusal.and_then(|refusal| Some(refusal.game.as_ref()?.name.as_str())),
        "picture_refused_side": refusal.and_then(|refusal| refusal.side),
        "picture_refused_row": refusal.and_then(|refusal| refusal.row.as_deref()),
        "no_picture_line": draft.no_picture_line(),
        "checks": draft.checks,
    }))
    .into_response()
}

fn went(outcome: Outcome) -> Response {
    Json(json!({ "result": outcome.result, "reason": outcome.reason })).into_response()
}

/// `POST /weekend-post/mail/send-to-me`.
pub async fn send_to_me(ctx: Ctx, body: Result<Json<Asked>, JsonRejection>) -> Response {
    let Ok(Json(asked)) = body else {
        return refused(StatusCode::BAD_REQUEST, "rows_invalid");
    };
    let send = |mail| async { ctx.mail().send(mail).await };
    let draft = match hand::draft(&ctx, asked).await {
        Ok(draft) => draft,
        Err(stop) => return stopped(stop),
    };
    match hand::send_to_me(&ctx, draft, send).await {
        Ok(sent) => went(sent.outcome),
        Err(stop) => stopped(stop),
    }
}

/// `POST /weekend-post/mail/send-to-all`.
pub async fn send_to_all(ctx: Ctx, body: Result<Json<ToEveryone>, JsonRejection>) -> Response {
    let Ok(Json(to)) = body else {
        return refused(StatusCode::BAD_REQUEST, "request_invalid");
    };
    let send = |mail| async { ctx.mail().send(mail).await };
    let draft = match hand::draft(&ctx, to.asked).await {
        Ok(draft) => draft,
        Err(stop) => return stopped(stop),
    };
    match hand::send_to_all(&ctx, draft, to.saw, send).await {
        Ok(sent) => went(sent.outcome),
        Err(stop) => stopped(stop),
    }
}

/// `GET /weekend-post/mail/sendings`: the last weekly sendings, with who sent
/// each by hand, and the held weekend that has not started.
pub async fn sendings(ctx: Ctx) -> Response {
    let Ok(sendings) = mail_sendings::last(ctx.db()).await else {
        return failed();
    };
    let today = Utc::now().with_timezone(&zone::of(&ctx)).date_naive();
    let Ok(held) = mail_sendings::held(ctx.db(), today, names::in_force(&ctx)).await else {
        return failed();
    };
    let ids: Vec<_> = sendings.iter().filter_map(|one| one.sent_by).collect();
    let Ok(names) = ctx.display_names(&ids).await else {
        return failed();
    };
    let sendings: Vec<_> = sendings
        .into_iter()
        .map(|one| {
            let by = one.sent_by.and_then(|id| names.get(&id));
            let mut listed = json!(one);
            listed["by"] = json!(by);
            listed
        })
        .collect();
    Json(json!({ "sendings": sendings, "held": held })).into_response()
}
