//! The `teams` module. See the tile spec in `../../README.md`.

use skali_module_api::{Command, Module, Permission, Route, Rule, Tile, Visibility};
use tile_teams_api::Roster;

mod api;
mod changes;
mod cli;
mod coaches;
mod contacts;
mod entries;
mod fetching;
mod html;
mod lead;
mod links;
mod list;
mod page;
mod practices;
mod repo;
mod roster;
mod run;
mod source;
mod sync;
mod tools;
mod website;

pub use run::{history, Run};

pub fn module() -> Module {
    Module::new("teams")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("teams")
                .title("Teams")
                .description("Every team, who coaches it and when it practises")
                .title_in("sv", "Lag")
                .description_in("sv", "Alla lag, vilka ledare de har och när de tränar")
                .icon("users")
                .available_with("teams.read")
                .route("/teams"),
        )
        .tile(
            Tile::new("teams-admin")
                .title("Teams settings")
                .description("Set up where the teams come from")
                .title_in("sv", "Laginställningar")
                .description_in("sv", "Ställ in varifrån lagen kommer")
                .icon("users-round")
                .available_with("teams.configure")
                .route("/teams/admin")
                .visibility(Visibility::Hidden),
        )
        // It is the grant of the tile that decides. `read` is public by rule, so
        // that `teams` can be granted to the public.
        .permissions([
            Permission::new("read", Rule::Public).tile("teams"),
            Permission::new("configure", Rule::LoggedIn).tile("teams-admin"),
        ])
        .routes([
            Route::get("/teams", "read", api::teams),
            Route::get("/admin/teams", "configure", api::admin_teams),
            Route::post("/admin/teams", "configure", api::add_team),
            Route::put("/admin/teams/{id}", "configure", api::change_team),
            Route::delete("/admin/teams/{id}", "configure", api::remove_team),
            Route::post("/admin/teams/{id}/restore", "configure", api::restore_team),
            Route::post("/admin/teams/{id}/keep", "configure", api::keep_team),
            Route::post("/admin/teams/{id}/coaches", "configure", entries::add_coach),
            Route::put(
                "/admin/teams/{id}/coaches/{coach}",
                "configure",
                entries::change_coach,
            ),
            Route::delete(
                "/admin/teams/{id}/coaches/{coach}",
                "configure",
                entries::delete_coach,
            ),
            Route::post(
                "/admin/teams/{id}/practices",
                "configure",
                entries::add_practice,
            ),
            Route::put(
                "/admin/teams/{id}/practices/{practice}",
                "configure",
                entries::change_practice,
            ),
            Route::delete(
                "/admin/teams/{id}/practices/{practice}",
                "configure",
                entries::delete_practice,
            ),
            Route::get("/admin/users", "configure", links::list),
            Route::put("/admin/users/{user}/teams", "configure", lead::set),
            Route::put(
                "/admin/teams/{id}/coaches/{coach}/user",
                "configure",
                links::link,
            ),
            Route::post(
                "/admin/teams/{id}/coaches/{coach}/user",
                "configure",
                links::register,
            ),
            Route::delete(
                "/admin/teams/{id}/coaches/{coach}/user",
                "configure",
                links::unlink,
            ),
            Route::get("/admin/source", "configure", api::get_source),
            Route::put("/admin/source", "configure", api::put_source),
            Route::post("/admin/sync", "configure", api::sync_now),
            Route::get("/admin/runs", "configure", api::runs),
        ])
        .commands([Command::new(cli::sync_command(), "configure", cli::sync)])
        .tools([tools::list_teams()])
        .offers(Roster, roster::read)
        .on_user_deleted(links::forget)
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
