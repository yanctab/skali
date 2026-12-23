//! The routes of the `context` module, served under `/api/modules/context`.

use skali_module_api::axum::Json;
use skali_module_api::serde_json::{json, Value};
use skali_module_api::Ctx;

use crate::source::{self, Source};

/// `GET /admin/source`.
pub async fn get_source(_ctx: Ctx) -> Json<Value> {
    Json(json!({ "source": null }))
}

/// `GET /admin/source/defaults`: what setting up a source starts from.
pub async fn defaults(_ctx: Ctx) -> Json<Source> {
    Json(source::defaults())
}
