//! The `calendar` module. See the tile spec in `../../README.md`.

use skali_module_api::axum::extract::{DefaultBodyLimit, Path};
use skali_module_api::axum::handler::Handler;
use skali_module_api::sqlx::PgConnection;
use skali_module_api::{
    Command, Ctx, DeletionResult, Module, Permission, Route, Rule, Tile, UserId, Visibility,
};
use tile_teams_api::Roster;

mod api;
mod aside;
mod check;
mod clashes;
mod cli;
mod coach_send;
mod events;
mod fetch;
mod game_changes;
mod group;
mod handling;
mod ical;
mod links;
mod manual;
mod mark;
mod pairs;
mod post;
mod repo;
mod request_mail;
mod request_send;
mod requests;
mod review;
mod saved;
mod season;
mod source;
mod svenskalag;
mod sync;
#[cfg(test)]
mod sync_routes_tests;
#[cfg(test)]
mod test_support;
mod tick;
mod tools;
mod why;
mod zone;

use post::mail_recipients::List;

pub fn module() -> Module {
    Module::new("calendar")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("calendar")
                .title("Club calendar")
                .description("Every event of the club")
                .title_in("sv", "Klubbkalender")
                .description_in("sv", "Klubbens alla aktiviteter")
                .icon("calendar-days")
                .available_with("calendar.read")
                .route("/calendar"),
        )
        .tile(
            Tile::new("team-calendar")
                .title("Team calendar")
                .description("Your teams' events and the club's")
                .title_in("sv", "Lagkalender")
                .description_in("sv", "Dina lags och klubbens aktiviteter")
                .icon("calendar-days")
                .available_with("calendar.team.read")
                .route("/calendar/team"),
        )
        .tile(
            Tile::new("games")
                .title("Game schedule")
                .description("The upcoming games of every team")
                .title_in("sv", "Matchschema")
                .description_in("sv", "Alla lags kommande matcher")
                .icon("calendar-days")
                .available_with("calendar.games.read")
                .route("/calendar/games"),
        )
        .tile(
            Tile::new("calendar-admin")
                .title("Calendar settings")
                .description("Set up where the calendar comes from")
                .title_in("sv", "Kalenderinställningar")
                .description_in("sv", "Ställ in varifrån kalendern kommer")
                .icon("calendar-cog")
                .available_with("calendar.configure")
                .route("/calendar/admin")
                .visibility(Visibility::Hidden),
        )
        .tile(
            Tile::new("weekend-post-admin")
                .title("Weekend post settings")
                .description("Set how the weekend post looks, reads and is mailed")
                .title_in("sv", "Inställningar för helginlägget")
                .description_in("sv", "Ställ in hur helginlägget ser ut, skrivs och mejlas")
                .icon("palette")
                .available_with("calendar.post.configure")
                .route("/calendar/weekend-post-admin")
                .visibility(Visibility::Hidden),
        )
        .tile(
            Tile::new("calendar-sync")
                .title("Sync calendar")
                .description("Fetch the latest events from the calendar")
                .title_in("sv", "Synka kalendern")
                .description_in("sv", "Hämta de senaste aktiviteterna till kalendern")
                .icon("refresh-cw")
                .available_with("calendar.sync")
                .route("/calendar/sync"),
        )
        // No page: its holders add, edit and delete in the views of the calendar
        .tile(
            Tile::new("calendar-edit")
                .title("Edit calendar")
                .description("Add, change and delete events in the calendar")
                .title_in("sv", "Redigera kalendern")
                .description_in("sv", "Lägg till, ändra och radera aktiviteter i kalendern")
                .icon("calendar-plus")
                .available_with("calendar.edit")
                .visibility(Visibility::Hidden),
        )
        .tile(
            Tile::new("weekend-post")
                .title("Weekend post")
                .description("The coming weekend, ready to post")
                .title_in("sv", "Helginlägg")
                .description_in("sv", "Den kommande helgen, klar att publicera")
                .icon("image")
                .available_with("calendar.post")
                .route("/calendar/weekend-post"),
        )
        // No page: its holders handle the requests for new times
        .tile(
            Tile::new("games-handle")
                .title("Handle game changes")
                .description("Receive the requests for new game times")
                .title_in("sv", "Hantera matchändringar")
                .description_in("sv", "Ta emot önskemål om nya matchtider")
                .icon("calendar-cog")
                .available_with("calendar.games.handle")
                .visibility(Visibility::Hidden),
        )
        // Each reading tile has its own read action. The others than those and
        // `post` take a logged-in user by rule, so that they cannot be granted
        // to the public; the grant of `calendar-admin` is left to admins.
        // `post.configure` is the weekend post's settings, `configure` the
        // sources.
        .permissions([
            Permission::new("read", Rule::Public).tile("calendar"),
            Permission::new("team.read", Rule::Public).tile("team-calendar"),
            Permission::new("games.read", Rule::Public).tile("games"),
            Permission::new("games.reschedule", Rule::LoggedIn).tile("games"),
            Permission::new("games.handle", Rule::LoggedIn).tile("games-handle"),
            Permission::new("edit", Rule::LoggedIn).tile("calendar-edit"),
            Permission::new("sync", Rule::LoggedIn).tile("calendar-sync"),
            Permission::new("runs.read", Rule::LoggedIn).tile("calendar-sync"),
            Permission::new("configure", Rule::LoggedIn).tile("calendar-admin"),
            Permission::new("post", Rule::Public).tile("weekend-post"),
            Permission::new("post.send", Rule::LoggedIn).tile("weekend-post"),
            Permission::new("post.configure", Rule::LoggedIn).tile("weekend-post-admin"),
        ])
        .tile_note("weekend-post", post::note::note)
        .routes([
            Route::get("/events", "read", api::read_events),
            Route::post("/events", "edit", manual::create),
            Route::get("/events/{id}", "edit", manual::read),
            Route::put("/events/{id}", "edit", manual::update),
            Route::delete("/events/{id}", "edit", manual::delete),
            Route::put("/events/{id}/game", "edit", mark::put),
            Route::post("/events/{id}/unmark", "edit", mark::unmark),
            Route::get("/events/{id}/description", "read", api::read_description),
            Route::get("/filter", "read", |ctx: Ctx| saved::read(ctx, "calendar")),
            Route::put("/filter", "read", |ctx: Ctx, body| {
                saved::save(ctx, "calendar", body)
            }),
            Route::get("/seasons", "read", api::read_seasons),
            Route::get("/teams", "read", api::read_teams),
            Route::get("/may-edit", "read", api::may_edit),
            Route::get("/timezone", "read", api::timezone),
            Route::get("/team/events", "team.read", api::read_team_events),
            Route::get(
                "/team/events/{id}/description",
                "team.read",
                api::read_description,
            ),
            Route::get("/team/seasons", "team.read", api::read_seasons),
            Route::get("/team/teams", "team.read", api::read_teams),
            Route::get("/team/may-edit", "team.read", api::may_edit),
            Route::get("/team/timezone", "team.read", api::timezone),
            Route::get("/team/filter", "team.read", |ctx: Ctx| {
                saved::read(ctx, "team-calendar")
            }),
            Route::put("/team/filter", "team.read", |ctx: Ctx, body| {
                saved::save(ctx, "team-calendar", body)
            }),
            Route::get("/games", "games.read", api::read_games),
            Route::get(
                "/games/events/{id}/description",
                "games.read",
                api::read_game_description,
            ),
            Route::get("/games/clashes", "games.read", api::read_clashes),
            // As the two `GET`s, with a visitor's own links in the body
            Route::post("/games", "games.read", links::read_games),
            Route::post("/games/clashes", "games.read", links::read_clashes),
            // Every reader: the handlers take a coach of one of the games, who
            // set the pair aside and an admin only
            Route::put("/games/set-aside/{one}/{other}", "games.read", aside::put),
            Route::delete(
                "/games/set-aside/{one}/{other}",
                "games.read",
                aside::delete,
            ),
            Route::get("/games/coaches", "games.read", api::read_coaches),
            Route::get("/games/requests", "games.reschedule", requests::read_mine),
            Route::get("/games/requests/sent", "games.read", handling::read_sent),
            Route::post(
                "/games/requests/send-to-coaches",
                "games.handle",
                coach_send::send,
            ),
            Route::post("/games/requests/close", "games.handle", review::close),
            Route::post(
                "/games/requests/{id}/keep-open",
                "games.handle",
                review::keep_open,
            ),
            Route::post(
                "/games/requests/{id}/state",
                "games.handle",
                handling::put_state,
            ),
            Route::post(
                "/games/requests/{id}/check",
                "games.handle",
                handling::check_time,
            ),
            Route::post(
                "/games/requests/{id}/take-back",
                "games.reschedule",
                handling::take_back,
            ),
            Route::post(
                "/games/requests/check",
                "games.reschedule",
                requests::check_suggestions,
            ),
            Route::put(
                "/games/requests/drafts/{id}",
                "games.reschedule",
                requests::put_draft,
            ),
            Route::post(
                "/games/requests/send",
                "games.reschedule",
                request_send::send,
            ),
            Route::delete(
                "/games/requests/{id}",
                "games.reschedule",
                requests::delete_draft,
            ),
            Route::get("/games/seasons", "games.read", api::read_game_seasons),
            Route::get("/games/teams", "games.read", api::read_game_teams),
            Route::get("/games/may-edit", "games.read", api::may_edit),
            Route::get("/games/timezone", "games.read", api::timezone),
            Route::get("/games/filter", "games.read", |ctx: Ctx| {
                saved::read(ctx, "games")
            }),
            Route::put("/games/filter", "games.read", |ctx: Ctx, body| {
                saved::save(ctx, "games", body)
            }),
            Route::get("/sync/sources", "sync", api::sync_list),
            Route::get("/sync/sources/{id}", "runs.read", api::sync_status),
            Route::post("/sync/sources/{id}", "sync", api::sync_now),
            Route::get("/admin/teams", "configure", pairs::list),
            Route::put("/admin/teams/pair", "configure", pairs::pair),
            Route::put("/admin/teams/colour", "configure", pairs::colour),
            Route::get("/admin/game-changes", "configure", game_changes::read),
            Route::put("/admin/game-changes", "configure", game_changes::put),
            Route::get("/admin/sources", "configure", api::list),
            Route::post("/admin/sources", "configure", api::create),
            Route::put("/admin/sources/{id}", "configure", api::update),
            Route::delete("/admin/sources/{id}", "configure", api::delete),
            Route::get("/weekend-post/weekend", "post", post::weekend),
            Route::get("/weekend-post", "post", post::routes::read_post),
            Route::post("/weekend-post/render", "post", post::routes::render),
            Route::get("/weekend-post/sample", "post", post::api::sample),
            Route::post(
                "/weekend-post/mail/preview",
                "post.send",
                post::send_routes::preview,
            ),
            Route::post(
                "/weekend-post/mail/send-to-me",
                "post.send",
                post::send_routes::send_to_me,
            ),
            Route::post(
                "/weekend-post/mail/send-to-all",
                "post.send",
                post::send_routes::send_to_all,
            ),
            Route::get(
                "/weekend-post/mail/sendings",
                "post.send",
                post::send_routes::sendings,
            ),
            Route::get(
                "/admin/weekend-post/setup",
                "post.configure",
                post::routes::setup,
            ),
            Route::get(
                "/admin/weekend-post/settings",
                "post.configure",
                post::routes::read_settings,
            ),
            Route::put(
                "/admin/weekend-post/settings",
                "post.configure",
                post::routes::put_settings,
            ),
            Route::get(
                "/admin/weekend-post/mail",
                "post.configure",
                post::mail_routes::read,
            ),
            Route::put(
                "/admin/weekend-post/mail",
                "post.configure",
                post::mail_routes::put,
            ),
            Route::post(
                "/admin/weekend-post/mail/recipients",
                "post.configure",
                |ctx: Ctx, body| post::mail_routes::add_recipient(ctx, List::Recipients, body),
            ),
            Route::delete(
                "/admin/weekend-post/mail/recipients/{id}",
                "post.configure",
                |ctx: Ctx, Path(id): Path<i64>| {
                    post::mail_routes::remove_recipient(ctx, List::Recipients, id)
                },
            ),
            Route::post(
                "/admin/weekend-post/mail/held-recipients",
                "post.configure",
                |ctx: Ctx, body| post::mail_routes::add_recipient(ctx, List::Held, body),
            ),
            Route::delete(
                "/admin/weekend-post/mail/held-recipients/{id}",
                "post.configure",
                |ctx: Ctx, Path(id): Path<i64>| {
                    post::mail_routes::remove_recipient(ctx, List::Held, id)
                },
            ),
            Route::get(
                "/admin/weekend-post/look",
                "post.configure",
                post::routes::read_look,
            ),
            Route::put(
                "/admin/weekend-post/look",
                "post.configure",
                post::routes::put_look,
            ),
            Route::post(
                "/admin/weekend-post/preview",
                "post.configure",
                post::routes::preview,
            ),
            Route::get(
                "/admin/weekend-post/venues",
                "post.configure",
                post::routes::venues,
            ),
            Route::get(
                "/admin/weekend-post/background",
                "post.configure",
                post::api::background,
            ),
            Route::post(
                "/admin/weekend-post/background",
                "post.configure",
                // axum's own limit for a body is below the picture's
                post::api::put_background
                    .layer(DefaultBodyLimit::max(post::image::MAX_BYTES + 1024)),
            ),
        ])
        .tools([
            tools::list_events(),
            tools::list_calendar_teams(),
            tools::list_games(),
            tools::list_game_clashes(),
            tools::list_seasons(),
            tools::list_weekend_home_games(),
        ])
        .commands([
            Command::new(cli::source_command(), "configure", cli::source),
            Command::new(cli::sync_command(), "sync", cli::sync),
            Command::new(cli::event_command(), "edit", cli::event),
            Command::new(post::cli::post_command(), "post.send", post::cli::post),
        ])
        .tick(tick::run)
        .needs(Roster)
        .on_user_deleted(forget)
        .migrations(skali_module_api::embed_migrations!("migrations"))
}

/// What the module removes of a user whose account is being deleted.
async fn forget(db: &mut PgConnection, user: UserId) -> DeletionResult {
    saved::forget(db, user).await?;
    requests::forget(db, user).await?;
    game_changes::forget(db, user).await
}
