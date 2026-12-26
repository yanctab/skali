//! The `calendar` module. See the tile spec in `../../README.md`.

use skali_module_api::{Command, Module, Permission, Route, Rule, Tile, Visibility};

mod api;
mod cli;
mod fetch;
mod ical;
mod repo;
mod source;
mod svenskalag;
mod sync;
#[cfg(test)]
mod sync_routes_tests;
mod tick;
mod zone;

pub fn module() -> Module {
    Module::new("calendar")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("calendar-admin")
                .title("Calendar settings")
                .description("Set up where the calendar comes from")
                .icon("calendar-cog")
                .available_with("calendar.configure")
                .route("/calendar/admin")
                .visibility(Visibility::Hidden),
        )
        .tile(
            Tile::new("calendar-sync")
                .title("Sync calendar")
                .description("Fetch the latest events from the calendar")
                .icon("refresh-cw")
                .available_with("calendar.sync")
                .route("/calendar/sync"),
        )
        // Both take a logged-in user by rule, so that neither can be granted
        // to the public; the grant of `calendar-admin` is left to admins.
        .permissions([
            Permission::new("sync", Rule::LoggedIn).tile("calendar-sync"),
            Permission::new("runs.read", Rule::LoggedIn).tile("calendar-sync"),
            Permission::new("configure", Rule::LoggedIn).tile("calendar-admin"),
        ])
        .routes([
            Route::get("/sync/sources", "sync", api::sync_list),
            Route::get("/sync/sources/{id}", "runs.read", api::sync_status),
            Route::post("/sync/sources/{id}", "sync", api::sync_now),
            Route::get("/admin/sources", "configure", api::list),
            Route::post("/admin/sources", "configure", api::create),
            Route::put("/admin/sources/{id}", "configure", api::update),
            Route::delete("/admin/sources/{id}", "configure", api::delete),
        ])
        .commands([
            Command::new(cli::source_command(), "configure", cli::source),
            Command::new(cli::sync_command(), "sync", cli::sync),
        ])
        .tick(tick::run)
        .migrations(skali_module_api::embed_migrations!("migrations"))
}
