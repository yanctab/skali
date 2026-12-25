//! The routes of the weekend post's settings, rows and text.

use std::collections::{HashMap, HashSet};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::{Days, NaiveDate, Utc};
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::{json, Value};
use skali_module_api::{sqlx, Ctx};

use super::layout::TOO_MANY;
use super::look::{Look, LookInput};
use super::names::Language;
use super::render::render_png;
use super::rows::{rows, Day, Input, Rows};
use super::saved::{self, Fields};
use super::settings::{self, Change, Settings};
use super::template::Templates;
use super::{image, sample, weekend, zone};
use crate::api;
use crate::games::{Filter, Listed};

/// How far ahead the venues are counted.
const COMING: Days = Days::new(56);

fn failed() -> Response {
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// A refusal the page can explain.
fn refused(status: StatusCode, reason: &str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}

/// The home games of next weekend as the rows of the post, and the settings
/// they were made with.
struct Weekend {
    saturday: NaiveDate,
    sunday: NaiveDate,
    listed: Rows,
    settings: Settings,
}

async fn next_weekend(ctx: &Ctx) -> Option<Weekend> {
    let (Ok(zone), Ok(settings)) = (zone(ctx).await, settings::load(ctx.db()).await) else {
        return None;
    };
    let (saturday, sunday) = weekend::next(Utc::now(), zone);
    let filter = Filter {
        from: Some(saturday),
        to: Some(sunday),
        ..Filter::default()
    };
    let games = api::games(ctx, &filter).await.ok()?;
    let games = games
        .into_iter()
        .map(|stored| Input::from(Listed::from(stored)))
        .collect();
    Some(Weekend {
        saturday,
        sunday,
        listed: rows(games, &settings.home_venues),
        settings,
    })
}

/// `GET /weekend-post`: the home games of next weekend, as the rows of the
/// post.
pub async fn read_post(ctx: Ctx) -> Response {
    let Some(weekend) = next_weekend(&ctx).await else {
        return failed();
    };
    Json(json!({
        "saturday": weekend.saturday,
        "sunday": weekend.sunday,
        "days": weekend.listed.days,
        "left_out": weekend.listed.left_out,
        // Without one no game is a home game, which the page says
        "venues_set": !weekend.settings.home_venues.is_empty(),
    }))
    .into_response()
}

/// The rows of the post that are ticked.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Ticked {
    rows: Vec<String>,
}

/// `POST /weekend-post/render`: the text of the post with the ticked rows, and
/// the picture of them on the stored background, or why there is none.
pub async fn render(ctx: Ctx, body: Result<Json<Ticked>, JsonRejection>) -> Response {
    let Ok(Json(ticked)) = body else {
        return refused(StatusCode::BAD_REQUEST, "rows_invalid");
    };
    let Some(Weekend {
        listed, settings, ..
    }) = next_weekend(&ctx).await
    else {
        return failed();
    };
    let Ok(templates) = settings.templates() else {
        return failed();
    };
    let Ok(Ok(look)) = saved::load(ctx.db())
        .await
        .map(|fields| fields.look(LookInput::default()))
    else {
        return failed();
    };
    let ticked: HashSet<&str> = ticked.rows.iter().map(String::as_str).collect();
    let coming: HashSet<&str> = listed
        .days
        .iter()
        .flat_map(|day| &day.rows)
        .map(|row| row.id.as_str())
        .collect();
    // A sync can take a game away while the page still lists it
    if !ticked.is_subset(&coming) {
        return refused(StatusCode::CONFLICT, "rows_changed");
    }
    let mut days = listed.days;
    for day in &mut days {
        day.rows.retain(|row| ticked.contains(row.id.as_str()));
    }
    days.retain(|day| !day.rows.is_empty());
    // Swedish until an admin can choose the language (#350)
    let text = templates.render(&days, Language::Swedish);
    let Ok(picture) = draw(&ctx, days, look, templates).await else {
        return failed();
    };
    let picture = Drawn::from(picture);
    Json(json!({
        "text": text,
        "png_base64": picture.png_base64,
        "picture_refused": picture.picture_refused,
    }))
    .into_response()
}

/// The picture as the routes answer it, or why there is none.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Drawn {
    png_base64: Option<String>,
    picture_refused: Option<&'static str>,
}

impl From<Result<Vec<u8>, &'static str>> for Drawn {
    fn from(drawn: Result<Vec<u8>, &'static str>) -> Self {
        Drawn {
            picture_refused: drawn.as_ref().err().copied(),
            png_base64: drawn.ok().map(|png| STANDARD.encode(png)),
        }
    }
}

/// The days drawn on the stored background, as a PNG, or why there is none.
async fn draw(
    ctx: &Ctx,
    days: Vec<Day>,
    look: Look,
    templates: Templates,
) -> Result<Result<Vec<u8>, &'static str>, sqlx::Error> {
    // A picture that could not be drawn: the cause is logged
    let not_drawn = |cause: &str| {
        tracing::warn!(cause, "the weekend post picture could not be drawn");
        Err("render_failed")
    };
    let Some(background) = image::background(ctx.db()).await? else {
        return Ok(Err("no_background"));
    };
    // Drawing takes a while, so it is kept off the server's own threads
    let drawn = tokio::task::spawn_blocking(move || {
        render_png(
            &days,
            &look,
            &templates,
            &background.bytes,
            &background.content_type,
            // Swedish until an admin can choose the language (#350)
            Language::Swedish,
        )
    });
    Ok(match drawn.await {
        Ok(Ok(png)) => Ok(png),
        Ok(Err(why)) if why == TOO_MANY => Err("too_many_games_for_area"),
        Ok(Err(why)) => not_drawn(&why),
        Err(why) => not_drawn(&why.to_string()),
    })
}

/// What the preview draws: a look, and how many made-up games.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Previewed {
    #[serde(flatten)]
    look: Fields,
    games: Option<Value>,
}

/// `POST /admin/weekend-post/preview`: a look that is not saved, drawn with
/// made-up games.
pub async fn preview(ctx: Ctx, body: Result<Json<Previewed>, JsonRejection>) -> Response {
    let Ok(Json(Previewed {
        look: fields,
        games,
    })) = body
    else {
        return refused(StatusCode::BAD_REQUEST, "look_invalid");
    };
    let games = match games {
        None => sample::USUAL,
        Some(number) => match number
            .as_u64()
            .filter(|number| (1..=sample::MOST).contains(number))
        {
            Some(number) => number,
            None => return refused(StatusCode::BAD_REQUEST, "games_out_of_range"),
        },
    };
    let look = match fields.look(LookInput::default()) {
        Ok(look) => look,
        Err(error) => return refused(StatusCode::BAD_REQUEST, error.reason),
    };
    let Ok(settings) = settings::load(ctx.db()).await else {
        return failed();
    };
    let Ok(templates) = settings.templates() else {
        return failed();
    };
    match draw(&ctx, sample::days(games), look, templates).await {
        Ok(drawn) => Json(Drawn::from(drawn)).into_response(),
        Err(_) => failed(),
    }
}

/// `POST /admin/weekend-post/sample`: the saved look drawn with the made-up
/// games of the preview, and stored as the sample.
pub async fn save_sample(ctx: Ctx) -> Response {
    let Ok(Ok(look)) = saved::load(ctx.db())
        .await
        .map(|fields| fields.look(LookInput::default()))
    else {
        return failed();
    };
    let Ok(settings) = settings::load(ctx.db()).await else {
        return failed();
    };
    let Ok(templates) = settings.templates() else {
        return failed();
    };
    let png = match draw(&ctx, sample::days(sample::USUAL), look, templates).await {
        Ok(Ok(png)) => png,
        // The sample there was stays
        Ok(Err(reason)) => return refused(StatusCode::CONFLICT, reason),
        Err(_) => return failed(),
    };
    if image::set_sample(ctx.db(), &png).await.is_err() {
        return failed();
    }
    let action = "games.weekend_post.sample_saved";
    if ctx.audit(action, None, json!({})).await.is_err() {
        return failed();
    }
    StatusCode::NO_CONTENT.into_response()
}

/// `GET /admin/weekend-post/settings`.
pub async fn read_settings(ctx: Ctx) -> Response {
    match settings::load(ctx.db()).await {
        Ok(settings) => Json(settings).into_response(),
        Err(_) => failed(),
    }
}

/// `PUT /admin/weekend-post/settings`.
pub async fn put_settings(ctx: Ctx, body: Result<Json<Change>, JsonRejection>) -> Response {
    let Ok(Json(mut change)) = body else {
        return refused(StatusCode::BAD_REQUEST, "settings_invalid");
    };
    if let Some(reason) = change.refusal() {
        return refused(StatusCode::BAD_REQUEST, reason);
    }
    change.home_venues = change.home_venues.map(settings::checked);
    let Ok(settings) = settings::save(ctx.db(), &change).await else {
        return failed();
    };
    // Counts only: the log holds no names (ADR 0016)
    let details = json!({ "home_venues": settings.home_venues.len() });
    let action = "games.weekend_post.settings_updated";
    if ctx.audit(action, None, details).await.is_err() {
        return failed();
    }
    Json(settings).into_response()
}

/// `GET /admin/weekend-post/look`.
pub async fn read_look(ctx: Ctx) -> Response {
    match saved::load(ctx.db()).await {
        Ok(look) => Json(look).into_response(),
        Err(_) => failed(),
    }
}

/// `PUT /admin/weekend-post/look`.
pub async fn put_look(ctx: Ctx, body: Result<Json<Fields>, JsonRejection>) -> Response {
    let Ok(Json(mut fields)) = body else {
        return refused(StatusCode::BAD_REQUEST, "look_invalid");
    };
    let look = match fields.look(LookInput::default()) {
        Ok(look) => look,
        Err(error) => return refused(StatusCode::BAD_REQUEST, error.reason),
    };
    // As the font files name it, which the page's list does too
    fields.font = look.font.family().to_string();
    if saved::save(ctx.db(), &fields).await.is_err() {
        return failed();
    }
    let action = "games.weekend_post.look_updated";
    if ctx.audit(action, None, json!({})).await.is_err() {
        return failed();
    }
    Json(fields).into_response()
}

/// `GET /admin/weekend-post/venues`: the venues of the games of the next
/// weeks, the most used first.
pub async fn venues(ctx: Ctx) -> Response {
    let today = api::today();
    let filter = Filter {
        from: Some(today),
        to: Some(today + COMING),
        ..Filter::default()
    };
    let Ok(games) = api::games(&ctx, &filter).await else {
        return failed();
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    for stored in games {
        if !stored.game.venue.is_empty() {
            *counts.entry(stored.game.venue).or_default() += 1;
        }
    }
    let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
    counts.sort_by(|(a, many), (b, few)| few.cmp(many).then_with(|| a.cmp(b)));
    let venues: Vec<_> = counts
        .into_iter()
        .map(|(venue, count)| json!({ "venue": venue, "count": count }))
        .collect();
    Json(json!({ "venues": venues })).into_response()
}
