//! The routes of the `hello` tile.

use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::Ctx;

use crate::repo;

/// What the tile says until an admin sets a greeting.
const DEFAULT_TEXT: &str = "Hello";
/// The longest greeting, in characters.
const MAX_CHARS: usize = 200;

#[derive(Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Greeting {
    pub text: String,
}

/// `GET /greeting`: the current greeting.
pub async fn read(ctx: Ctx) -> Response {
    match repo::latest(ctx.db()).await {
        Ok(text) => Json(Greeting {
            text: text.unwrap_or_else(|| DEFAULT_TEXT.to_string()),
        })
        .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `PUT /greeting`: sets the greeting. Earlier greetings are kept.
pub async fn write(ctx: Ctx, Json(greeting): Json<Greeting>) -> Response {
    let text = greeting.text.trim();
    if text.is_empty() {
        return refused("text_empty");
    }
    if text.chars().count() > MAX_CHARS {
        return refused("text_too_long");
    }
    match repo::add(ctx.db(), text).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn refused(reason: &'static str) -> Response {
    let body = Json(json!({ "reason": reason }));
    (StatusCode::BAD_REQUEST, body).into_response()
}
