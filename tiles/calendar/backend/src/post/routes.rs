//! The routes of the weekend post's settings, rows and text.

use std::collections::{HashMap, HashSet};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::{Days, NaiveDate};
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::{json, Value};
use skali_module_api::{sqlx, Ctx, MailState};

use super::look::{Look, LookInput};
use super::mail_recipients::List;
use super::names;
use super::render::{self, render_png, NotDrawn};
use super::rows::{rename, rows, Day, Input, Misnamed, Names, Rows};
use super::saved::{self, Fields};
use super::settings::{self, Change, Settings};
use super::template::Templates;
use super::{games, image, mail_recipients, sample, weekend_of};
use crate::zone;

/// How far ahead the venues are counted.
const COMING: Days = Days::new(56);

pub(super) fn failed() -> Response {
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// A refusal the page can explain.
pub(super) fn refused(status: StatusCode, reason: &str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}

/// The home games of a weekend as the rows of the post, and the settings
/// they were made with.
pub(super) struct Weekend {
    pub saturday: NaiveDate,
    pub sunday: NaiveDate,
    pub listed: Rows,
    pub settings: Settings,
}

pub(super) async fn next_weekend(ctx: &Ctx) -> Option<Weekend> {
    let (saturday, sunday) = weekend_of(ctx, None);
    home_weekend(ctx, saturday, sunday).await
}

/// The home games of that weekend; `None` when they cannot be read.
pub(super) async fn home_weekend(
    ctx: &Ctx,
    saturday: NaiveDate,
    sunday: NaiveDate,
) -> Option<Weekend> {
    let settings = settings::load(ctx.db(), names::in_force(ctx)).await.ok()?;
    let games = games(ctx, saturday, sunday).await.ok()?;
    let games = games.into_iter().map(Input::from).collect();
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

/// The rows of the post that are ticked, and shorter names for some of them
/// by their id.
#[derive(Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Ticked {
    rows: Vec<String>,
    #[serde(default)]
    names: HashMap<String, Names>,
}

/// `POST /weekend-post/render`: the text of the post with the ticked rows, and
/// the picture of them on the stored background, or why there is none. The
/// shorter names are for this answer only, and are not stored.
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
    let days = match ticked_days(listed.days, &ticked.rows, &ticked.names) {
        Ok((days, _)) => days,
        Err((status, reason, _)) => return refused(status, reason),
    };
    let Some(made) = make(&ctx, &settings, days).await else {
        return failed();
    };
    let picture = Drawn::from(made.picture);
    Json(json!({
        "text": made.text,
        "png_base64": picture.png_base64,
        "picture_refused": picture.picture_refused,
        "picture_refused_game": picture.picture_refused_game,
        "picture_refused_side": picture.picture_refused_side,
        "picture_refused_row": picture.picture_refused_row,
    }))
    .into_response()
}

/// Why ticked rows are refused: the status, the reason and the row it is about.
pub(super) type NotTicked = (StatusCode, &'static str, Option<String>);

/// The ticked rows of these days, with the shorter names and how many of
/// those there are, or why the answer is refused.
pub(super) fn ticked_days(
    mut days: Vec<Day>,
    ticked: &[String],
    names: &HashMap<String, Names>,
) -> Result<(Vec<Day>, usize), NotTicked> {
    let coming: HashSet<&str> = days
        .iter()
        .flat_map(|day| &day.rows)
        .map(|row| row.id.as_str())
        .collect();
    // A sync can take a game away while the page still lists it
    if let Some(gone) = ticked.iter().find(|row| !coming.contains(row.as_str())) {
        return Err((StatusCode::CONFLICT, "rows_changed", Some(gone.clone())));
    }
    let ticked: HashSet<&str> = ticked.iter().map(String::as_str).collect();
    for day in &mut days {
        day.rows.retain(|row| ticked.contains(row.id.as_str()));
    }
    days.retain(|day| !day.rows.is_empty());
    let changed = rename(&mut days, names).map_err(|misnamed| {
        let (reason, row) = match misnamed {
            Misnamed::Name => ("name_invalid", None),
            Misnamed::Row(row) => ("name_row_not_in_post", Some(row)),
        };
        (StatusCode::BAD_REQUEST, reason, row)
    })?;
    Ok((days, changed))
}

/// A post made of the rows of some days.
pub(super) struct Made {
    pub text: String,
    /// The picture as a PNG, or why there is none.
    pub picture: Result<Vec<u8>, Refusal>,
}

/// Why a post has no picture, as the routes answer it.
pub(super) struct Refusal {
    pub reason: &'static str,
    /// The game whose row is too wide for the area.
    pub game: Option<render::Game>,
    /// The id of that row.
    pub row: Option<String>,
    /// Which of its names is to be shortened: `home` or `away`.
    pub side: Option<&'static str>,
}

impl From<&'static str> for Refusal {
    fn from(reason: &'static str) -> Self {
        Refusal {
            reason,
            game: None,
            row: None,
            side: None,
        }
    }
}

/// The post of these days, with the saved templates, look and background;
/// `None` when they cannot be read.
pub(super) async fn make(ctx: &Ctx, settings: &Settings, days: Vec<Day>) -> Option<Made> {
    let language = names::in_force(ctx);
    let templates = settings.templates(language).ok()?;
    let fields = saved::load(ctx.db()).await.ok()?;
    let look = fields.look(LookInput::default()).ok()?;
    let text = templates.render(&days, language);
    let picture = draw(ctx, days, look, templates).await.ok()?;
    Some(Made { text, picture })
}

/// The picture as the routes answer it, or why there is none.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
struct Drawn {
    png_base64: Option<String>,
    picture_refused: Option<&'static str>,
    picture_refused_game: Option<String>,
    picture_refused_side: Option<&'static str>,
    picture_refused_row: Option<String>,
}

impl From<Result<Vec<u8>, Refusal>> for Drawn {
    fn from(drawn: Result<Vec<u8>, Refusal>) -> Self {
        let (png, refusal) = match drawn {
            Ok(png) => (Some(png), None),
            Err(refusal) => (None, Some(refusal)),
        };
        Drawn {
            png_base64: png.map(|png| STANDARD.encode(png)),
            picture_refused: refusal.as_ref().map(|refusal| refusal.reason),
            picture_refused_side: refusal.as_ref().and_then(|refusal| refusal.side),
            picture_refused_row: refusal.as_ref().and_then(|refusal| refusal.row.clone()),
            picture_refused_game: refusal
                .and_then(|refusal| refusal.game)
                .map(|game| game.name),
        }
    }
}

/// The days drawn on the stored background, as a PNG, or why there is none.
async fn draw(
    ctx: &Ctx,
    days: Vec<Day>,
    look: Look,
    templates: Templates,
) -> Result<Result<Vec<u8>, Refusal>, sqlx::Error> {
    // A picture that could not be drawn: the cause is logged
    let not_drawn = |cause: &str| {
        tracing::warn!(cause, "the weekend post picture could not be drawn");
        Err("render_failed".into())
    };
    let Some(background) = image::background(ctx.db()).await? else {
        return Ok(Err("no_background".into()));
    };
    let language = names::in_force(ctx);
    // Drawing takes a while, so it is kept off the server's own threads
    let drawn = tokio::task::spawn_blocking(move || {
        render_png(
            &days,
            &look,
            &templates,
            &background.bytes,
            &background.content_type,
            language,
        )
    });
    Ok(match drawn.await {
        Ok(Ok(png)) => Ok(png),
        Ok(Err(NotDrawn::TooMany)) => Err("too_many_games_for_area".into()),
        Ok(Err(NotDrawn::TooWide { game, row, side })) => Err(Refusal {
            reason: "row_too_wide_for_area",
            game: Some(game),
            row: Some(row),
            side: Some(side.word()),
        }),
        Ok(Err(NotDrawn::Failed(why))) => not_drawn(&why),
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
    let Ok(settings) = settings::load(ctx.db(), names::in_force(&ctx)).await else {
        return failed();
    };
    let Ok(templates) = settings.templates(names::in_force(&ctx)) else {
        return failed();
    };
    let days = sample::days(games, names::in_force(&ctx));
    match draw(&ctx, days, look, templates).await {
        Ok(drawn) => Json(Drawn::from(drawn)).into_response(),
        Err(_) => failed(),
    }
}

/// The look drawn with the made-up games of the preview, and stored as the
/// sample; why there is no new one, when it cannot be drawn. `None` when
/// something cannot be read or stored.
async fn redraw_sample(ctx: &Ctx, look: Look) -> Option<Option<Refusal>> {
    let settings = settings::load(ctx.db(), names::in_force(ctx)).await.ok()?;
    let templates = settings.templates(names::in_force(ctx)).ok()?;
    let days = sample::days(sample::USUAL, names::in_force(ctx));
    let png = match draw(ctx, days, look, templates).await.ok()? {
        Ok(png) => png,
        // The sample there was stays
        Err(refusal) => return Some(Some(refusal)),
    };
    image::set_sample(ctx.db(), &png).await.ok()?;
    let action = "calendar.weekend_post.sample_saved";
    ctx.audit(action, None, json!({})).await.ok()?;
    Some(None)
}

/// Draws the sample anew with the saved look, after what it is drawn on has
/// changed. With no saved look there is none to draw, and one that cannot be
/// drawn leaves the sample as it was. `None` as for `redraw_sample`.
pub(super) async fn redraw_saved_sample(ctx: &Ctx) -> Option<()> {
    let Some(fields) = saved::saved(ctx.db()).await.ok()? else {
        return Some(());
    };
    let look = fields.look(LookInput::default()).ok()?;
    redraw_sample(ctx, look).await.map(|_| ())
}

/// `GET /admin/weekend-post/settings`.
pub async fn read_settings(ctx: Ctx) -> Response {
    match settings::load(ctx.db(), names::in_force(&ctx)).await {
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
    let Ok(settings) = settings::save(ctx.db(), &change, names::in_force(&ctx)).await else {
        return failed();
    };
    // Counts only: the log holds no names (ADR 0016)
    let details = json!({ "home_venues": settings.home_venues.len() });
    let action = "calendar.weekend_post.settings_updated";
    if ctx.audit(action, None, details).await.is_err() {
        return failed();
    }
    Json(settings).into_response()
}

/// `GET /admin/weekend-post/setup`: what is set for the first post. Home venues
/// and recipients are counted.
pub async fn setup(ctx: Ctx) -> Response {
    let Ok(state) = ctx.mail().state().await else {
        return failed();
    };
    let mail = match state {
        MailState::Configured => "configured",
        MailState::TestInbox => "test_inbox",
        MailState::NotConfigured | MailState::PasswordUnreadable => "missing",
    };
    let background = image::background(ctx.db()).await;
    let venues = settings::load(ctx.db(), names::in_force(&ctx)).await;
    let recipients = mail_recipients::list(ctx.db(), List::Recipients).await;
    let (Ok(background), Ok(venues), Ok(recipients)) = (background, venues, recipients) else {
        return failed();
    };
    Json(json!({
        "mail": mail,
        "background": background.is_some(),
        "home_venues": venues.home_venues.len(),
        "recipients": recipients.len(),
    }))
    .into_response()
}

/// `GET /admin/weekend-post/look`.
pub async fn read_look(ctx: Ctx) -> Response {
    match saved::load(ctx.db()).await {
        Ok(look) => Json(look).into_response(),
        Err(_) => failed(),
    }
}

/// `PUT /admin/weekend-post/look`: stores the look and draws the sample with
/// it. The answer is the look, and why there is no new sample, if so.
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
    let action = "calendar.weekend_post.look_updated";
    if ctx.audit(action, None, json!({})).await.is_err() {
        return failed();
    }
    let Some(refusal) = redraw_sample(&ctx, look).await else {
        return failed();
    };
    let mut answer = json!(fields);
    answer["sample_refused"] = json!(refusal.map(|refusal| refusal.reason));
    Json(answer).into_response()
}

/// `GET /admin/weekend-post/venues`: the venues of the games of the next
/// weeks, the most used first.
pub async fn venues(ctx: Ctx) -> Response {
    let today = zone::today(&ctx);
    let Ok(games) = games(&ctx, today, today + COMING).await else {
        return failed();
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    for game in games {
        if !game.venue.is_empty() {
            *counts.entry(game.venue).or_default() += 1;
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
