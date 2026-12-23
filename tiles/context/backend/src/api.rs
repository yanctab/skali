//! The routes of the `context` module, served under `/api/modules/context`.

use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use crate::repo;
use crate::source::{self, Invalid, Source};

/// `GET /admin/source`.
pub async fn get_source(ctx: Ctx) -> Response {
    match repo::load(ctx.db()).await {
        Ok(source) => Json(json!({ "source": source })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `PUT /admin/source`: sets up the source or changes it.
pub async fn put_source(ctx: Ctx, source: Result<Json<Source>, JsonRejection>) -> Response {
    let Ok(Json(source)) = source else {
        return refused(StatusCode::BAD_REQUEST, "source_invalid");
    };
    let source = match source.checked() {
        Ok(source) => source.named(),
        Err(invalid) => return refused(StatusCode::BAD_REQUEST, reason(invalid)),
    };
    if repo::save(ctx.db(), &source).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if ctx
        .audit("context.source.updated", None, json!({}))
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    Json(source).into_response()
}

/// `GET /admin/source/defaults`: what setting up a source starts from.
pub async fn defaults(_ctx: Ctx) -> Json<Source> {
    Json(source::defaults())
}

fn reason(invalid: Invalid) -> &'static str {
    match invalid {
        Invalid::StartUrl => "start_url_invalid",
        Invalid::OtherUrl => "other_url_invalid",
        Invalid::Pattern => "pattern_invalid",
        Invalid::Interval => "interval_unknown",
        Invalid::SectionNameEmpty => "section_name_empty",
        Invalid::SectionNameTwice => "section_name_twice",
    }
}

fn refused(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
