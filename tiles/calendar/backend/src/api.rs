//! The routes of the `calendar` module, served under `/api/modules/calendar`.
//! The work is in functions that take a [`Ctx`] and return a result.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::future::Future;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Tz;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::{Path, Query};
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::Json;
use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx, DisplayNames, UserId};

use crate::aside::{self, Aside, SetBy};
use crate::clashes::{self, Mark, Marked, Person};
use crate::events::{Filter, Listed, Page};
use crate::game_changes;
use crate::source::{Invalid, Kind, Skipped, Source, SourceRecord, Status};
use crate::sync::{self, By, Counts, Outcome, Preview, Run, SyncError, Trigger};
use crate::why::Why;
use crate::{events, fetch, group, handling, links, pairs, repo, season, zone};
use tile_teams_api::Team;

/// A source as it is written: its name, whether it syncs daily, and its kind
/// with the settings.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SourceInput {
    pub name: String,
    #[serde(default = "daily")]
    pub sync_daily: bool,
    #[serde(flatten)]
    pub source: Source,
}

fn daily() -> bool {
    true
}

/// Why a source was not saved.
#[derive(Debug)]
pub enum SaveError {
    /// The name is blank.
    NameEmpty,
    /// Another source has the name.
    NameTaken,
    /// The settings are not accepted.
    Invalid(Invalid),
    /// No source has that id.
    SourceUnknown,
    Database,
    /// The source was saved, but the audit log could not be written.
    NotAudited,
}

/// Why a source was not deleted.
#[derive(Debug)]
pub enum RemoveError {
    /// No source has that id.
    SourceUnknown,
    /// A sync of the source is running.
    SyncRunning,
    Database,
    /// The source is deleted, but the audit log could not be written.
    NotAudited,
}

/// What a reader asks of the events, as it is written. An empty text is as
/// if it were not there.
#[derive(Debug, Default)]
pub struct Asked {
    pub teams: Vec<String>,
    /// The coaches picked on the game schedule, whose games are listed with
    /// those of `teams`. Only its routes hear this.
    pub coaches: Vec<String>,
    /// A visitor's own links, from the body of a `POST`, see [`links`].
    pub links: Vec<links::Link>,
    /// Passes over the links kept for a logged-in user. Only the tool
    /// `list_game_clashes` asks this: it gives no one's own links.
    pub without_kept_links: bool,
    /// `true` lists the games that clash, of the game schedule only.
    pub clashes: Option<String>,
    /// `true` lists the games on a day with games in other halls, of the game
    /// schedule only. With `clashes` it lists the games of either.
    pub other_halls: Option<String>,
    /// `true` lists the games without a coach, where two or more coaches are
    /// picked, along with those of the other boxes.
    pub no_coach: Option<String>,
    /// `true` lists the games with a request the caller sees, of the game
    /// schedule only. With the other boxes it lists the games of any.
    pub requests: Option<String>,
    pub kinds: Vec<String>,
    /// A season, such as `HT-26`.
    pub season: Option<String>,
    /// A day as `2027-08-31`.
    pub from: Option<String>,
    pub to: Option<String>,
    /// `svenskalag` or `manual`.
    pub origin: Option<String>,
    /// Only the tool `list_games` asks by status: no route takes it.
    pub status: Option<Status>,
    /// Whether club events are listed: they are unless this says not.
    pub club: Option<String>,
    /// Only events that ended before this day.
    pub before: Option<String>,
    /// The size of a page, from 1 to [`MOST`]; everything without it.
    pub limit: Option<String>,
    pub offset: Option<String>,
}

/// The most events a page can hold.
pub const MOST: i64 = 200;

impl From<Vec<(String, String)>> for Asked {
    /// The parameters of a query; `team`, `coach` and `kind` can be given
    /// again and again. Others than these are passed over.
    fn from(parameters: Vec<(String, String)>) -> Self {
        let mut asked = Asked::default();
        for (name, value) in parameters {
            if value.is_empty() {
                continue;
            }
            match name.as_str() {
                "team" => asked.teams.push(value),
                "coach" => asked.coaches.push(value),
                "clashes" => asked.clashes = Some(value),
                "other_halls" => asked.other_halls = Some(value),
                "no_coach" => asked.no_coach = Some(value),
                "requests" => asked.requests = Some(value),
                "kind" => asked.kinds.push(value),
                "season" => asked.season = Some(value),
                "from" => asked.from = Some(value),
                "to" => asked.to = Some(value),
                "origin" => asked.origin = Some(value),
                "club" => asked.club = Some(value),
                "before" => asked.before = Some(value),
                "limit" => asked.limit = Some(value),
                "offset" => asked.offset = Some(value),
                _ => {}
            }
        }
        asked
    }
}

/// Why a reader got no events.
#[derive(Debug)]
pub enum ReadError {
    DateInvalid,
    SeasonInvalid,
    KindInvalid,
    OriginInvalid,
    ClubInvalid,
    ClashesInvalid,
    OtherHallsInvalid,
    LinkInvalid,
    NoCoachInvalid,
    RequestsInvalid,
    LimitInvalid,
    OffsetInvalid,
    /// The team calendar was asked for no team.
    TeamMissing,
    Database,
}

/// A yes or no of a query: `default` when it is not there.
fn flag(value: Option<&str>, default: bool, refusal: ReadError) -> Result<bool, ReadError> {
    match value {
        None => Ok(default),
        Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(_) => Err(refusal),
    }
}

fn filter(asked: Asked) -> Result<Filter, ReadError> {
    let day = |value: Option<String>| {
        value
            .map(|value| {
                value
                    .parse::<NaiveDate>()
                    .ok()
                    // Years the database can compare with
                    .filter(|day| (1..=9999).contains(&day.year()))
                    .ok_or(ReadError::DateInvalid)
            })
            .transpose()
    };
    let (mut from, mut to) = (day(asked.from)?, day(asked.to)?);
    if let Some(name) = asked.season {
        let (first, last) = season::dates(&name).ok_or(ReadError::SeasonInvalid)?;
        from = from.max(Some(first));
        to = Some(to.map_or(last, |to| to.min(last)));
    }
    let kinds = asked.kinds.iter().map(|kind| match kind.as_str() {
        "match" => Ok(Kind::Match),
        "cup" => Ok(Kind::Cup),
        "practice" => Ok(Kind::Practice),
        "event" => Ok(Kind::Event),
        _ => Err(ReadError::KindInvalid),
    });
    let origin = match asked.origin.as_deref() {
        None => None,
        Some("svenskalag") => Some("svenskalag"),
        Some("manual") => Some("manual"),
        Some(_) => return Err(ReadError::OriginInvalid),
    };
    let club = flag(asked.club.as_deref(), true, ReadError::ClubInvalid)?;
    let limit = asked
        .limit
        .map(|limit| {
            let limit = limit.parse().ok();
            limit
                .filter(|limit| (1..=MOST).contains(limit))
                .ok_or(ReadError::LimitInvalid)
        })
        .transpose()?;
    let offset = match asked.offset {
        Some(offset) => offset
            .parse()
            .ok()
            .filter(|offset| *offset >= 0)
            .ok_or(ReadError::OffsetInvalid)?,
        None => 0,
    };
    let kinds = kinds.collect::<Result<Vec<_>, _>>()?;
    Ok(Filter {
        before: day(asked.before)?,
        limit,
        offset,
        teams: asked.teams,
        club,
        kinds: (!kinds.is_empty()).then_some(kinds),
        origin,
        status: asked.status,
        from,
        to,
        ids: None,
    })
}

/// The events a reader asked for, the earliest first.
pub async fn events(ctx: &Ctx, asked: Asked) -> Result<Page, ReadError> {
    events::list(ctx, &filter(asked)?)
        .await
        .map_err(|_| ReadError::Database)
}

/// The kinds that are games: those of the game schedule.
const GAMES: [Kind; 2] = [Kind::Match, Kind::Cup];

/// Whose games a reader picked, where they picked a coach.
struct Picked {
    /// The teams picked and those of the picked coaches.
    teams: Vec<String>,
    /// Their coaches, who are the ones checked.
    users: HashSet<UserId>,
    /// The picked coaches, in the order they were picked.
    coaches: Vec<group::Coach>,
    /// The teams picked besides them.
    named: Vec<String>,
}

impl Picked {
    /// Group mode: two or more coaches share the games between them.
    fn is_group(&self) -> bool {
        self.coaches.len() > 1
    }
}

/// What the coaches and teams that are asked for come to; none where no coach
/// is. A visitor picks no coach, as coach names never reach one.
fn picked(seen: &links::Seen, teams: &[String], coaches: &[String]) -> Picked {
    let asked: HashSet<String> = teams.iter().map(|team| team.to_lowercase()).collect();
    let mut users: HashSet<UserId> = seen
        .teams
        .iter()
        .filter(|(name, _)| asked.contains(&name.to_lowercase()))
        .flat_map(|(_, team)| &team.coaches)
        .filter_map(|coach| coach.user)
        .collect();
    let named = teams.to_vec();
    let mut teams: BTreeSet<String> = teams.iter().cloned().collect();
    let picks: Vec<String> = coaches.iter().map(|name| name.to_lowercase()).collect();
    let place = |person: &Person| {
        let name = person.name.to_lowercase();
        picks.iter().position(|pick| *pick == name)
    };
    let mut people: Vec<&Person> = seen
        .people
        .iter()
        .filter(|person| place(person).is_some())
        .collect();
    people.sort_by_key(|person| place(person));
    for person in &people {
        users.extend(&person.users);
        teams.extend(person.teams.iter().cloned());
    }
    let coaches = people
        .into_iter()
        .map(|person| {
            let only_own = |team: &&String| {
                let mut users = person.users.iter();
                users.any(|&user| seen.only_own(user, team))
            };
            group::Coach {
                name: person.name.clone(),
                teams: person.teams.clone(),
                own: person.teams.iter().filter(only_own).cloned().collect(),
            }
        })
        .collect();
    Picked {
        teams: teams.into_iter().collect(),
        users,
        coaches,
        named,
    }
}

/// What the game schedule is asked for, but for the boxes.
struct Schedule {
    /// The games of the filter.
    filter: Filter,
    /// Whose they are, where a coach is picked.
    picked: Option<Picked>,
    /// The teams and coaches as the caller sees them: read where a coach is
    /// picked or the clashes are wanted.
    seen: Option<links::Seen>,
}

/// Reads what is asked for. `clashes` is set where the clash rules will run,
/// which need the teams as the caller sees them.
async fn games_asked(ctx: &Ctx, mut asked: Asked, clashes: bool) -> Result<Schedule, ReadError> {
    let coaches = std::mem::take(&mut asked.coaches);
    let own = std::mem::take(&mut asked.links);
    let kept = !asked.without_kept_links;
    let mut filter = filter(asked)?;
    let pick = !coaches.is_empty() && ctx.actor().user().is_some();
    let seen = match pick || clashes {
        true => Some(links::seen(ctx, &own, kept).await?),
        false => None,
    };
    let picked = seen
        .as_ref()
        .filter(|_| pick)
        .map(|seen| picked(seen, &filter.teams, &coaches));
    if let Some(picked) = &picked {
        filter.teams = picked.teams.clone();
        filter.club = false;
    }
    let mut kinds = filter.kinds.unwrap_or_else(|| GAMES.to_vec());
    kinds.retain(|kind| GAMES.contains(kind));
    // A coach who is gone has no games: no team at all would be every team
    if picked
        .as_ref()
        .is_some_and(|picked| picked.teams.is_empty())
    {
        kinds.clear();
    }
    filter.kinds = Some(kinds);
    Ok(Schedule {
        filter,
        picked,
        seen,
    })
}

/// The matches and cups a reader asked for, the earliest first. The kinds
/// that are asked for narrow these two, and never add to them.
pub async fn games(ctx: &Ctx, asked: Asked) -> Result<Page, ReadError> {
    let clashing = flag(asked.clashes.as_deref(), false, ReadError::ClashesInvalid)?;
    let apart = flag(
        asked.other_halls.as_deref(),
        false,
        ReadError::OtherHallsInvalid,
    )?;
    let without = flag(asked.no_coach.as_deref(), false, ReadError::NoCoachInvalid)?;
    let requested = flag(asked.requests.as_deref(), false, ReadError::RequestsInvalid)?;
    let Schedule {
        mut filter,
        picked,
        seen,
    } = games_asked(ctx, asked, clashing || apart).await?;
    // Without a group there is no coach to be without: the box is passed over
    let without = without && picked.as_ref().is_some_and(Picked::is_group);
    if let Some(seen) = seen.filter(|_| clashing || apart || without) {
        let ids = ticked(ctx, &seen.teams, picked.as_ref(), clashing, apart, without)
            .await
            .map_err(|_| ReadError::Database)?;
        filter.ids = Some(ids);
    }
    if requested {
        let ids = handling::listed(ctx)
            .await
            .map_err(|_| ReadError::Database)?;
        filter.ids.get_or_insert_default().extend(ids);
    }
    events::list(ctx, &filter)
        .await
        .map_err(|_| ReadError::Database)
}

/// The games that the ticked boxes list, any of them.
async fn ticked(
    ctx: &Ctx,
    teams: &HashMap<String, Team>,
    picked: Option<&Picked>,
    clashing: bool,
    apart: bool,
    without: bool,
) -> Result<Vec<i64>, sqlx::Error> {
    let checked = picked.map(|picked| &picked.users);
    let events = coming(ctx).await?;
    let margin = game_changes::settings(ctx.db()).await?.margin;
    let now = Utc::now();
    let mut ids = HashSet::new();
    let aside = Aside::load(ctx.db()).await?;
    if clashing {
        let mut marked = clashes::marks(&events, teams, checked, now, margin);
        aside.take_from(&mut marked);
        ids.extend(marked.into_keys());
    }
    if apart {
        ids.extend(clashes::other_halls(&events, teams, checked, now));
    }
    if let Some(picked) = picked.filter(|_| without) {
        let games = group::group(
            &events,
            teams,
            &picked.coaches,
            &picked.named,
            now,
            margin,
            &aside,
        );
        let without = games.into_iter().filter(|game| game.no_coach);
        ids.extend(without.map(|game| game.game.id));
    }
    Ok(ids.into_iter().collect())
}

/// The games from today on that are not cancelled: what the clash rules read.
pub(crate) async fn coming(ctx: &Ctx) -> Result<Vec<Listed>, sqlx::Error> {
    let filter = Filter {
        teams: Vec::new(),
        club: false,
        kinds: Some(GAMES.to_vec()),
        origin: None,
        status: Some(Status::Scheduled),
        from: Some(zone::today(ctx)),
        to: None,
        before: None,
        limit: None,
        offset: 0,
        ids: None,
    };
    Ok(events::list(ctx, &filter).await?.events)
}

/// The events of the teams asked for, one or several, and always the club
/// events, the earliest first.
pub async fn team_events(ctx: &Ctx, mut asked: Asked) -> Result<Page, ReadError> {
    if asked.teams.is_empty() {
        return Err(ReadError::TeamMissing);
    }
    asked.club = None;
    events(ctx, asked).await
}

/// `GET /team/events`.
pub async fn read_team_events(
    ctx: Ctx,
    Query(parameters): Query<Vec<(String, String)>>,
) -> Response {
    answered("events", team_events(&ctx, parameters.into()).await)
}

/// `GET /events`.
pub async fn read_events(ctx: Ctx, Query(parameters): Query<Vec<(String, String)>>) -> Response {
    answered("events", events(&ctx, parameters.into()).await)
}

/// `GET /games`.
pub async fn read_games(ctx: Ctx, Query(parameters): Query<Vec<(String, String)>>) -> Response {
    answered("games", games(&ctx, parameters.into()).await)
}

/// A game that clashes, as `GET /games/clashes` answers it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Clashing {
    #[serde(flatten)]
    pub game: Listed,
    #[serde(flatten)]
    pub marked: Marked,
}

/// How many coming games there are of what is asked for, and how many of them
/// clash.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Count {
    pub games: usize,
    pub clashing: usize,
}

/// The coming games that clash, and the coaches of each team.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Clashes {
    /// The earliest first.
    pub games: Vec<Clashing>,
    /// By the calendar's name of the team.
    pub coaches: BTreeMap<String, Vec<String>>,
    pub count: Count,
    /// Where two or more coaches are picked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<group::Group>,
    /// The pairs that would clash, were they not set aside; the earliest
    /// first.
    pub set_aside: Vec<SetAside>,
}

/// A pair of games that is set aside.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SetAside {
    pub games: [Listed; 2],
    /// The mark that the pair would have.
    pub mark: Mark,
    /// Who set it aside; not told to a visitor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub at: DateTime<Tz>,
    /// Whether the reader may undo it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub may_undo: bool,
}

/// What the clash rules find of what is asked for, with the coach names that
/// no visitor may be given: what the page and the MCP tool answer from.
pub struct Found {
    /// The coming games that the rules read, the earliest first.
    pub events: Vec<Listed>,
    /// Which of them clash, by their id.
    pub marked: BTreeMap<i64, Marked>,
    /// The clashing pairs that are set aside, and so not among them.
    pub set_aside: Vec<(i64, i64, Mark, SetBy)>,
    /// The coming games that what is asked for lists, the boxes aside.
    pub listed: Vec<Listed>,
    /// Where two or more coaches are picked.
    pub group: Option<group::Group>,
    /// The teams and coaches as the caller sees them.
    pub seen: links::Seen,
}

/// Which coming games clash, by the picked coaches and those of the picked
/// teams where a coach is picked.
pub async fn found(ctx: &Ctx, asked: Asked) -> Result<Found, ReadError> {
    let Schedule {
        mut filter,
        picked,
        seen,
    } = games_asked(ctx, asked, true).await?;
    // Always read for the clashes
    let seen = seen.ok_or(ReadError::Database)?;
    filter.status = Some(Status::Scheduled);
    filter.from = filter.from.max(Some(zone::today(ctx)));
    (filter.before, filter.limit, filter.offset) = (None, None, 0);
    let failed = |_| ReadError::Database;
    let events = coming(ctx).await.map_err(failed)?;
    let checked = picked.as_ref().map(|picked| &picked.users);
    let margin = game_changes::settings(ctx.db())
        .await
        .map_err(failed)?
        .margin;
    let now = Utc::now();
    let aside = Aside::load(ctx.db()).await.map_err(failed)?;
    let mut marked = clashes::marks(&events, &seen.teams, checked, now, margin);
    let set_aside = aside.take_from(&mut marked);
    let listed = events::list(ctx, &filter).await.map_err(failed)?.events;
    let listed: Vec<_> = listed
        .into_iter()
        .filter(|game| game.ends_at > now)
        .collect();
    let group = picked
        .as_ref()
        .filter(|picked| picked.is_group())
        .map(|picked| {
            let games = group::group(
                &events,
                &seen.teams,
                &picked.coaches,
                &picked.named,
                now,
                margin,
                &aside,
            );
            group::among(games, &listed)
        });
    Ok(Found {
        events,
        marked,
        set_aside,
        listed,
        group,
        seen,
    })
}

/// [`found`] as the page is answered, with the count of what is asked for,
/// which the boxes do not narrow. Coach names never reach a visitor (ADR 0036
/// §5).
pub async fn clashes(ctx: &Ctx, asked: Asked) -> Result<Clashes, ReadError> {
    let Found {
        events,
        mut marked,
        set_aside,
        listed,
        group,
        seen,
    } = found(ctx, asked).await?;
    let count = Count {
        games: listed.len(),
        clashing: listed
            .iter()
            .filter(|game| marked.contains_key(&game.id))
            .count(),
    };
    let set_aside = told_set_aside(ctx, &events, set_aside)
        .await
        .map_err(|_| ReadError::Database)?;
    if let Some(user) = ctx.actor().user() {
        offer_set_aside(user.id, &seen.paired, &events, &mut marked);
    }
    let games = events
        .into_iter()
        .filter_map(|game| {
            let marked = marked.remove(&game.id)?;
            Some(Clashing { game, marked })
        })
        .collect::<Vec<_>>();
    let mut answer = Clashes {
        games,
        coaches: BTreeMap::new(),
        count,
        group,
        set_aside,
    };
    if ctx.actor().user().is_none() {
        for game in &mut answer.games {
            for clash in &mut game.marked.clashes {
                clash.coaches.clear();
            }
        }
        return Ok(answer);
    }
    answer.coaches = seen
        .paired
        .into_iter()
        .map(|(name, team)| {
            let coaches = team.coaches.into_iter().map(|coach| coach.name);
            (name, coaches.collect())
        })
        .collect();
    Ok(answer)
}

/// The set-aside pairs as they are answered, the earliest first. Who set one
/// aside is told to a logged-in reader only.
async fn told_set_aside(
    ctx: &Ctx,
    events: &[Listed],
    mut pairs: Vec<(i64, i64, Mark, SetBy)>,
) -> Result<Vec<SetAside>, sqlx::Error> {
    let order: HashMap<i64, usize> = events.iter().map(|game| game.id).zip(0..).collect();
    pairs.sort_by_key(|&(one, other, ..)| (order[&one], order[&other]));
    let names = match ctx.actor().user() {
        Some(_) => {
            let by: Vec<_> = pairs.iter().map(|(.., set)| set.user).collect();
            ctx.display_names(&by).await?
        }
        None => DisplayNames::new(),
    };
    let game = |id: i64| events[order[&id]].clone();
    let timezone = zone::of(ctx);
    let mut told = Vec::new();
    for (one, other, mark, set) in pairs {
        told.push(SetAside {
            games: [game(one), game(other)],
            mark,
            by: names.get(&set.user).map(ToString::to_string),
            at: set.at.with_timezone(&timezone),
            may_undo: aside::may_undo(ctx, set.user).await,
        });
    }
    Ok(told)
}

/// Says which clashes the user may set aside: a Clash or a Tight of which they
/// coach one of the two teams.
fn offer_set_aside(
    user: UserId,
    teams: &HashMap<String, Team>,
    events: &[Listed],
    marked: &mut BTreeMap<i64, Marked>,
) {
    let team: HashMap<i64, &str> = events
        .iter()
        .map(|game| (game.id, game.team.as_str()))
        .collect();
    for (id, marked) in marked {
        for clash in &mut marked.clashes {
            let of = [team[id], team[&clash.with]];
            clash.may_set_aside =
                aside::settable(clash.mark) && aside::coaches_one(user, teams, of);
        }
    }
}

/// `GET /games/clashes`.
pub async fn read_clashes(ctx: Ctx, Query(parameters): Query<Vec<(String, String)>>) -> Response {
    match clashes(&ctx, parameters.into()).await {
        Ok(clashes) => Json(clashes).into_response(),
        Err(error) => unread(error),
    }
}

/// The coaches who can be picked, those of the teams that have games. None to
/// a visitor.
pub async fn coaches(ctx: &Ctx) -> Result<Vec<Person>, ReadError> {
    if ctx.actor().user().is_none() {
        return Ok(Vec::new());
    }
    // A logged-in user's links are those on the server: none are asked for
    Ok(links::seen(ctx, &[], true).await?.people)
}

/// The coaches of those of the `paired` teams that have games. A pick is told
/// and resolved among the same ones, so that a name means the same in both.
pub async fn pickable(
    ctx: &Ctx,
    mut paired: HashMap<String, Team>,
) -> Result<Vec<Person>, sqlx::Error> {
    let with_games = events::teams(ctx.db(), Some(&GAMES)).await?;
    paired.retain(|name, _| with_games.contains(name));
    let coaches = paired.values().flat_map(|team| &team.coaches);
    let linked: Vec<UserId> = coaches.filter_map(|coach| coach.user).collect();
    let users = ctx.display_names(&linked).await?;
    Ok(clashes::people(&paired, &users))
}

/// `GET /games/coaches`.
pub async fn read_coaches(ctx: Ctx) -> Response {
    match coaches(&ctx).await {
        Ok(coaches) => Json(json!({ "coaches": coaches })).into_response(),
        Err(error) => unread(error),
    }
}

/// A page of events under `name`, or why there is none.
pub fn answered(name: &str, read: Result<Page, ReadError>) -> Response {
    match read {
        Ok(page) => Json(json!({ name: page.events, "more": page.more })).into_response(),
        Err(error) => unread(error),
    }
}

/// Why nothing was read.
pub fn unread(error: ReadError) -> Response {
    let reason = match error {
        ReadError::DateInvalid => "date_invalid",
        ReadError::SeasonInvalid => "season_invalid",
        ReadError::KindInvalid => "kind_invalid",
        ReadError::OriginInvalid => "origin_invalid",
        ReadError::ClubInvalid => "club_invalid",
        ReadError::ClashesInvalid => "clashes_invalid",
        ReadError::OtherHallsInvalid => "other_halls_invalid",
        ReadError::LinkInvalid => "link_invalid",
        ReadError::NoCoachInvalid => "no_coach_invalid",
        ReadError::RequestsInvalid => "requests_invalid",
        ReadError::LimitInvalid => "limit_invalid",
        ReadError::OffsetInvalid => "offset_invalid",
        ReadError::TeamMissing => "team_missing",
        ReadError::Database => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    refused(StatusCode::BAD_REQUEST, reason)
}

/// The seasons that have events, the newest first.
pub async fn seasons(ctx: &Ctx) -> Result<Vec<season::Season>, sqlx::Error> {
    Ok(season::of(events::days(ctx, None).await?))
}

/// The seasons that have games, the newest first, each with the teams that
/// have them.
pub async fn game_seasons(ctx: &Ctx) -> Result<Vec<season::Season>, sqlx::Error> {
    Ok(season::of(events::days(ctx, Some(&GAMES)).await?))
}

/// `GET /seasons`.
pub async fn read_seasons(ctx: Ctx) -> Response {
    listed("seasons", seasons(&ctx).await)
}

/// `GET /games/seasons`.
pub async fn read_game_seasons(ctx: Ctx) -> Response {
    listed("seasons", game_seasons(&ctx).await)
}

/// `GET /teams`.
pub async fn read_teams(ctx: Ctx) -> Response {
    named_teams(&ctx, None).await
}

/// `GET /may-edit` and its likes of the other views: whether the caller may
/// change events, which a page asks before it shows the controls.
pub async fn may_edit(ctx: Ctx) -> Response {
    let may_edit = ctx.authorize("edit", None).await.is_ok();
    Json(json!({ "may_edit": may_edit })).into_response()
}

/// `GET /timezone` and its likes of the other views: the zone the calendar
/// tells times in, by which a page knows what day it is there. skali's own
/// route for it is for admins only.
pub async fn timezone(ctx: Ctx) -> Response {
    Json(json!({ "timezone": zone::of(&ctx).name() })).into_response()
}

/// `GET /games/teams`.
pub async fn read_game_teams(ctx: Ctx) -> Response {
    named_teams(&ctx, Some(&GAMES)).await
}

/// The teams that have events of these kinds, and each one's colour.
async fn named_teams(ctx: &Ctx, kinds: Option<&[Kind]>) -> Response {
    let read = async {
        let teams = events::teams(ctx.db(), kinds).await?;
        let mut colours: HashMap<String, i16> =
            repo::team_colours(ctx.db()).await?.into_iter().collect();
        // Of the teams that are listed only
        colours.retain(|team, _| teams.contains(team));
        Ok::<_, sqlx::Error>((teams, colours))
    };
    match read.await {
        Ok((teams, colours)) => Json(json!({ "teams": teams, "colours": colours })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /events/{id}/description` and its like of the team calendar.
pub async fn read_description(ctx: Ctx, Path(id): Path<i64>) -> Response {
    described(&ctx, id, None).await
}

/// `GET /games/events/{id}/description`: of a match or a cup only.
pub async fn read_game_description(ctx: Ctx, Path(id): Path<i64>) -> Response {
    described(&ctx, id, Some(&GAMES)).await
}

/// The description of an event, to a logged-in user only: it is free text of
/// many people. A visitor is answered as for an event without one, and not
/// refused, which would send the page away as one that is not permitted.
async fn described(ctx: &Ctx, id: i64, kinds: Option<&[Kind]>) -> Response {
    let read = match ctx.actor().user() {
        Some(_) => events::description(ctx.db(), id, kinds).await,
        None => Ok(Some(String::new())),
    };
    match read {
        Ok(Some(description)) => Json(json!({ "description": description })).into_response(),
        Ok(None) => refused(StatusCode::NOT_FOUND, "event_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// What was read, under `name`.
fn listed(name: &str, read: Result<impl Serialize, sqlx::Error>) -> Response {
    match read {
        Ok(found) => Json(json!({ name: found })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Every source, by name.
pub async fn sources(ctx: &Ctx) -> Result<Vec<SourceRecord>, sqlx::Error> {
    repo::sources(ctx.db()).await
}

/// The kind only goes into the audit log: the settings can carry a private
/// key.
///
/// `skipped` is how many events a sync could not read; their titles stay out.
async fn audit(ctx: &Ctx, action: &str, source: &SourceRecord, skipped: usize) -> Result<(), ()> {
    let id = source.id.to_string();
    let mut details = json!({ "source": source.source.kind() });
    if skipped > 0 {
        details["skipped"] = json!(skipped);
    }
    ctx.audit(action, Some(("source", &id)), details)
        .await
        .map_err(|_| ())
}

/// The name, the settings and the daily sync as they are to be stored.
fn checked(input: SourceInput) -> Result<(String, Source, bool), SaveError> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(SaveError::NameEmpty);
    }
    let source = input.source.checked().map_err(SaveError::Invalid)?;
    Ok((name, source, input.sync_daily))
}

/// The database's message is dropped: it can quote the settings.
fn not_saved(error: sqlx::Error) -> SaveError {
    match error.as_database_error() {
        Some(error) if error.is_unique_violation() => SaveError::NameTaken,
        _ => SaveError::Database,
    }
}

pub async fn create_source(ctx: &Ctx, input: SourceInput) -> Result<SourceRecord, SaveError> {
    let (name, source, sync_daily) = checked(input)?;
    let created = repo::insert_source(ctx.db(), &name, &source, sync_daily)
        .await
        .map_err(not_saved)?;
    audit(ctx, "calendar.source.created", &created, 0)
        .await
        .map_err(|()| SaveError::NotAudited)?;
    Ok(created)
}

/// Replaces the source with that id.
pub async fn update_source(
    ctx: &Ctx,
    id: i64,
    input: SourceInput,
) -> Result<SourceRecord, SaveError> {
    let (name, source, sync_daily) = checked(input)?;
    let updated = repo::update_source(ctx.db(), id, &name, &source, sync_daily)
        .await
        .map_err(not_saved)?
        .ok_or(SaveError::SourceUnknown)?;
    audit(ctx, "calendar.source.updated", &updated, 0)
        .await
        .map_err(|()| SaveError::NotAudited)?;
    Ok(updated)
}

/// Deletes a source with its imported events and runs, for good.
pub async fn remove_source(ctx: &Ctx, id: i64) -> Result<SourceRecord, RemoveError> {
    let not_deleted = |_: sqlx::Error| RemoveError::Database;
    let mut transaction = ctx.db().begin().await.map_err(not_deleted)?;
    // A sync's lock, not waited for: a sync can fetch for a minute
    if !repo::lock_sync(&mut transaction, id)
        .await
        .map_err(not_deleted)?
    {
        return Err(RemoveError::SyncRunning);
    }
    let removed = repo::delete_source(&mut transaction, id)
        .await
        .map_err(not_deleted)?
        .ok_or(RemoveError::SourceUnknown)?;
    transaction.commit().await.map_err(not_deleted)?;
    audit(ctx, "calendar.source.deleted", &removed, 0)
        .await
        .map_err(|()| RemoveError::NotAudited)?;
    Ok(removed)
}

/// What a sync of a source would change now; nothing is written, not to the
/// audit log either.
pub async fn preview_sync(
    ctx: &Ctx,
    source: &SourceRecord,
    feed: impl Future<Output = Result<Vec<u8>, Why>>,
    confirmed: bool,
) -> Result<Preview, SyncError> {
    sync::preview(ctx.db(), source, feed, confirmed, Utc::now(), zone::of(ctx)).await
}

/// Why a sync started by a user did not end as it should.
#[derive(Debug)]
pub enum SyncSourceError {
    Sync(SyncError),
    /// The run was logged, but the audit log could not be written.
    NotAudited,
}

/// Syncs a source for the user of `ctx`, who goes into the run and the audit
/// log by id.
pub async fn sync_source(
    ctx: &Ctx,
    source: &SourceRecord,
    trigger: Trigger,
    feed: impl Future<Output = Result<Vec<u8>, Why>>,
    confirmed: bool,
) -> Result<Run, SyncSourceError> {
    let by = By {
        trigger,
        actor: ctx.actor().user().map(|user| user.id),
        confirmed,
    };
    let run = sync::sync(ctx.db(), source, feed, by, Utc::now(), zone::of(ctx))
        .await
        .map_err(SyncSourceError::Sync)?;
    audit(ctx, "calendar.source.synced", source, run.skipped.len())
        .await
        .map_err(|()| SyncSourceError::NotAudited)?;
    Ok(run)
}

/// The calendar of a source, fetched when the sync reads it.
pub fn fetched(source: &SourceRecord) -> impl Future<Output = Result<Vec<u8>, Why>> {
    let url = source.source.url().to_string();
    async move { fetch::calendar(&url).await }
}

/// The settings of a source as the one who syncs sees them. The calendar
/// address is not one of them: it can carry a private key.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct ShownSource {
    pub kind: &'static str,
    pub team_suffix: String,
    pub cup_words: Vec<String>,
    pub practice_words: Vec<String>,
}

/// A run as the sync page lists it: not who started it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct ListedRun {
    pub id: i64,
    pub trigger: String,
    /// In the club's timezone.
    pub started_at: DateTime<Tz>,
    pub finished_at: DateTime<Tz>,
    pub result: Outcome,
    #[serde(flatten)]
    pub counts: Counts,
    /// In English; `why` is the same as a code.
    pub error: Option<String>,
    pub why: Option<Why>,
    /// The first of the events that could not be read.
    pub skipped: Vec<Skipped>,
    /// How many could not be read.
    pub skipped_count: usize,
}

/// How many skipped events a listed run names.
const NAMED_SKIPPED: usize = 20;

fn listed_run(mut run: Run, timezone: Tz) -> ListedRun {
    let skipped_count = run.skipped.len();
    run.skipped.truncate(NAMED_SKIPPED);
    ListedRun {
        id: run.id,
        trigger: run.trigger,
        started_at: run.started_at.with_timezone(&timezone),
        finished_at: run.finished_at.with_timezone(&timezone),
        result: run.result,
        counts: run.counts,
        error: run.error,
        why: run.why,
        skipped: run.skipped,
        skipped_count,
    }
}

/// A source as the sync page lists it.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SyncableSource {
    pub id: i64,
    pub name: String,
    pub sync_daily: bool,
}

impl From<&SourceRecord> for SyncableSource {
    fn from(source: &SourceRecord) -> Self {
        SyncableSource {
            id: source.id,
            name: source.name.clone(),
            sync_daily: source.sync_daily,
        }
    }
}

/// How a source is doing: what it syncs from and how the last syncs ended.
#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SourceStatus {
    #[serde(flatten)]
    pub listed: SyncableSource,
    pub source: ShownSource,
    /// The latest first.
    pub runs: Vec<ListedRun>,
}

/// How many runs the sync page shows.
const SHOWN_RUNS: i64 = 10;

async fn source_by_id(ctx: &Ctx, id: i64) -> Result<Option<SourceRecord>, sqlx::Error> {
    Ok(sources(ctx)
        .await?
        .into_iter()
        .find(|source| source.id == id))
}

/// The status of the source with that id; none when there is no such source.
pub async fn source_status(ctx: &Ctx, id: i64) -> Result<Option<SourceStatus>, sqlx::Error> {
    let Some(record) = source_by_id(ctx, id).await? else {
        return Ok(None);
    };
    let runs = repo::runs(ctx.db(), id, Some(SHOWN_RUNS)).await?;
    let listed = SyncableSource::from(&record);
    let kind = record.source.kind();
    // Field by field, so that a new setting is not shown by itself
    let Source::Svenskalag(settings) = record.source;
    Ok(Some(SourceStatus {
        listed,
        source: ShownSource {
            kind,
            team_suffix: settings.team_suffix,
            cup_words: settings.cup_words,
            practice_words: settings.practice_words,
        },
        runs: runs
            .into_iter()
            .map(|run| listed_run(run, zone::of(ctx)))
            .collect(),
    }))
}

/// `GET /admin/sources`.
pub async fn list(ctx: Ctx) -> Response {
    match sources(&ctx).await {
        Ok(sources) => Json(json!({ "sources": sources })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `POST /admin/sources`.
pub async fn create(ctx: Ctx, body: Result<Json<SourceInput>, JsonRejection>) -> Response {
    // Not axum's own refusal, which repeats the value it could not read
    let Ok(Json(input)) = body else {
        return refused(StatusCode::BAD_REQUEST, "source_invalid");
    };
    match create_source(&ctx, input).await {
        Ok(source) => (StatusCode::CREATED, Json(source)).into_response(),
        Err(error) => not_saved_answer(error),
    }
}

/// `PUT /admin/sources/{id}`.
pub async fn update(
    ctx: Ctx,
    Path(id): Path<i64>,
    body: Result<Json<SourceInput>, JsonRejection>,
) -> Response {
    let Ok(Json(input)) = body else {
        return refused(StatusCode::BAD_REQUEST, "source_invalid");
    };
    match update_source(&ctx, id, input).await {
        Ok(source) => Json(source).into_response(),
        Err(error) => not_saved_answer(error),
    }
}

fn not_saved_answer(error: SaveError) -> Response {
    match error {
        SaveError::NameEmpty => refused(StatusCode::BAD_REQUEST, "name_empty"),
        SaveError::NameTaken => refused(StatusCode::CONFLICT, "name_taken"),
        SaveError::Invalid(Invalid::UrlNotHttps) => {
            refused(StatusCode::BAD_REQUEST, "url_not_https")
        }
        SaveError::SourceUnknown => refused(StatusCode::NOT_FOUND, "source_unknown"),
        SaveError::Database | SaveError::NotAudited => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// `DELETE /admin/sources/{id}`.
pub async fn delete(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match remove_source(&ctx, id).await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(RemoveError::SourceUnknown) => refused(StatusCode::NOT_FOUND, "source_unknown"),
        Err(RemoveError::SyncRunning) => refused(StatusCode::CONFLICT, "sync_running"),
        Err(RemoveError::Database | RemoveError::NotAudited) => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// `GET /sync/sources`: with whether the caller is an admin, for the page to
/// link to the settings.
pub async fn sync_list(ctx: Ctx) -> Response {
    let is_admin = ctx.actor().user().is_some_and(|user| user.is_admin);
    let Ok(sources) = sources(&ctx).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let sources: Vec<SyncableSource> = sources.iter().map(SyncableSource::from).collect();
    Json(json!({ "sources": sources, "is_admin": is_admin })).into_response()
}

/// `GET /sync/sources/{id}`.
pub async fn sync_status(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match source_status(&ctx, id).await {
        Ok(Some(status)) => Json(status).into_response(),
        Ok(None) => refused(StatusCode::NOT_FOUND, "source_unknown"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The body of Sync now.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct SyncNow {
    /// The user has said that many events may be deleted.
    pub confirm: bool,
}

/// `POST /sync/sources/{id}`: fetches the source's calendar and syncs it.
pub async fn sync_now(ctx: Ctx, Path(id): Path<i64>, Json(asked): Json<SyncNow>) -> Response {
    let source = match source_by_id(&ctx, id).await {
        Ok(Some(source)) => source,
        Ok(None) => return refused(StatusCode::NOT_FOUND, "source_unknown"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    match pairs::teams_set_up(&ctx).await {
        Ok(true) => {}
        Ok(false) => return refused(StatusCode::CONFLICT, "teams_first"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
    // A task of its own: a closed page drops the request, and the sync must
    // still come to its end, logged and audited
    let timezone = zone::of(&ctx);
    let done = tokio::spawn(async move {
        let feed = fetched(&source);
        sync_source(&ctx, &source, Trigger::Manual, feed, asked.confirm).await
    });
    match done.await {
        // Also a run that failed or stopped: the body says how it ended
        Ok(Ok(run)) => Json(listed_run(run, timezone)).into_response(),
        Ok(Err(SyncSourceError::Sync(SyncError::AlreadyRunning))) => {
            refused(StatusCode::CONFLICT, "sync_running")
        }
        Ok(Err(SyncSourceError::Sync(SyncError::SourceUnknown))) => {
            refused(StatusCode::NOT_FOUND, "source_unknown")
        }
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn refused(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
