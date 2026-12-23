//! The routes of the `games` tile, served under `/api/modules/games`.

use skali_module_api::axum::Json;
use skali_module_api::serde_json::{json, Value};
use skali_module_api::Ctx;

/// `GET /about`: a first route to build on. `ctx` gives who is acting
/// (`ctx.actor()`), a further permission check (`ctx.authorize(..)`) and
/// the database (`ctx.db()`), where this tile's tables are `games.<table>`.
pub async fn about(_ctx: Ctx) -> Json<Value> {
    Json(json!({ "tile": "games" }))
}
