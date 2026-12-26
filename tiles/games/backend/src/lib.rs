//! The `games` module. See the tile spec in `../../README.md`.

use skali_module_api::axum::extract::DefaultBodyLimit;
use skali_module_api::axum::handler::Handler;
use skali_module_api::{Command, Module, Permission, Route, Rule, Tile, Visibility};

mod api;
mod cli;
mod fetch;
mod games;
mod ical;
mod post;
mod repo;
mod season;
mod source;
mod svenskalag;
mod sync;
#[cfg(test)]
mod sync_routes_tests;
mod tick;
mod tools;

pub fn module() -> Module {
    Module::new("games")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("games")
                .title("Game schedule")
                .description("The upcoming games of every team")
                .icon("calendar-days")
                .available_with("games.read")
                .route("/games"),
        )
        .tile(
            Tile::new("games-admin")
                .title("Games settings")
                .description("Set up the seasons of the games")
                .icon("calendar-cog")
                .available_with("games.configure")
                .route("/games/admin")
                .visibility(Visibility::Hidden),
        )
        .tile(
            Tile::new("games-sync")
                .title("Sync games")
                .description("Fetch the latest games from the calendar")
                .icon("refresh-cw")
                .available_with("games.sync")
                .route("/games/sync"),
        )
        .tile(
            Tile::new("weekend-post")
                .title("Weekend post")
                .description("The coming weekend, ready to post")
                .icon("image")
                .available_with("games.post")
                .route("/games/weekend-post"),
        )
        // It is the grant of the tile that decides. `read` and `post` are public
        // by rule, so that `games` and `weekend-post` can be granted to the
        // public; the others take a logged-in user, and the grant of
        // `games-admin` is left to admins.
        .permissions([
            Permission::new("read", Rule::Public).tile("games"),
            Permission::new("sync", Rule::LoggedIn).tile("games-sync"),
            Permission::new("runs.read", Rule::LoggedIn).tile("games-sync"),
            Permission::new("configure", Rule::LoggedIn).tile("games-admin"),
            Permission::new("post", Rule::Public).tile("weekend-post"),
        ])
        .routes([
            Route::get("/games", "read", api::read),
            Route::get("/seasons", "read", api::read_season_list),
            Route::get("/sync/seasons", "sync", api::sync_list),
            Route::get("/sync/seasons/{id}", "runs.read", api::sync_status),
            Route::post("/sync/seasons/{id}", "sync", api::sync_now),
            Route::get("/admin/seasons", "configure", api::list),
            Route::post("/admin/seasons", "configure", api::create),
            Route::get("/admin/seasons/defaults", "configure", api::defaults),
            Route::delete("/admin/seasons/{id}", "configure", api::delete),
            Route::put("/admin/seasons/{id}/source", "configure", api::put_source),
            Route::put("/admin/seasons/{id}/dates", "configure", api::put_dates),
            Route::get("/weekend-post/weekend", "post", post::weekend),
            Route::get("/weekend-post", "post", post::routes::read_post),
            Route::post("/weekend-post/render", "post", post::routes::render),
            Route::get("/weekend-post/sample", "post", post::api::sample),
            Route::get(
                "/admin/weekend-post/settings",
                "configure",
                post::routes::read_settings,
            ),
            Route::put(
                "/admin/weekend-post/settings",
                "configure",
                post::routes::put_settings,
            ),
            Route::get(
                "/admin/weekend-post/look",
                "configure",
                post::routes::read_look,
            ),
            Route::put(
                "/admin/weekend-post/look",
                "configure",
                post::routes::put_look,
            ),
            Route::post(
                "/admin/weekend-post/preview",
                "configure",
                post::routes::preview,
            ),
            Route::post(
                "/admin/weekend-post/sample",
                "configure",
                post::routes::save_sample,
            ),
            Route::get(
                "/admin/weekend-post/venues",
                "configure",
                post::routes::venues,
            ),
            Route::get(
                "/admin/weekend-post/background",
                "configure",
                post::api::background,
            ),
            Route::post(
                "/admin/weekend-post/background",
                "configure",
                // axum's own limit for a body is below the picture's
                post::api::put_background
                    .layer(DefaultBodyLimit::max(post::image::MAX_BYTES + 1024)),
            ),
        ])
        .commands([
            Command::new(cli::seasons_command(), "configure", cli::seasons),
            Command::new(cli::sync_command(), "sync", cli::sync),
            Command::new(cli::games_command(), "read", cli::games),
            Command::new(cli::runs_command(), "runs.read", cli::runs),
            Command::new(post::cli::post_command(), "configure", post::cli::post),
        ])
        .tools([
            tools::list_games(),
            tools::list_seasons(),
            tools::list_weekend_home_games(),
        ])
        .tick(tick::run)
        .migrations(skali_module_api::embed_migrations!("migrations"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tile_is_available_with_a_permission_it_declares() {
        let module = module();
        for tile in &module.tiles {
            let name = tile
                .available_with
                .as_deref()
                .expect("every tile names a permission");
            assert!(module.rule_for(name).is_some(), "{name} is not declared");
        }
    }
}
