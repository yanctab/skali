//! The routes of the `teams` module, served under `/api/modules/teams`.

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use crate::source::Source;
use crate::{repo, source};

/// `GET /admin/source`: the source, `null` when none is saved, and what the
/// form starts from then.
pub async fn get_source(ctx: Ctx) -> Response {
    match repo::load(ctx.db()).await {
        Ok(saved) => {
            Json(json!({ "source": saved, "defaults": source::defaults() })).into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `PUT /admin/source`: saves the source and gives it as saved.
pub async fn put_source(ctx: Ctx, source: Result<Json<Source>, JsonRejection>) -> Response {
    let Ok(Json(source)) = source else {
        return refused(StatusCode::BAD_REQUEST, "source_invalid");
    };
    let source = match source.checked() {
        Ok(source) => source,
        Err(invalid) => return refused(StatusCode::BAD_REQUEST, invalid.reason()),
    };
    if repo::save(ctx.db(), &source).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if ctx
        .audit("teams.source.updated", None, json!({}))
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    Json(source).into_response()
}

fn refused(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
