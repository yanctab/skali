//! The `teams` module. See the tile spec in `../../README.md`.

use skali_module_api::{Command, Module, Permission, Route, Rule, Tile, Visibility};

mod api;
mod changes;
mod cli;
mod coaches;
mod contacts;
mod fetching;
mod html;
mod list;
mod page;
mod practices;
mod repo;
mod run;
mod source;
mod sync;
mod website;

pub use run::{history, Run};

pub fn module() -> Module {
    Module::new("teams")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("teams-admin")
                .title("Teams settings")
                .description("Set up where the teams come from")
                .icon("users-round")
                .available_with("teams.configure")
                .route("/teams/admin")
                .visibility(Visibility::Hidden),
        )
        .permissions([Permission::new("configure", Rule::LoggedIn).tile("teams-admin")])
        .routes([
            Route::get("/admin/source", "configure", api::get_source),
            Route::put("/admin/source", "configure", api::put_source),
        ])
        .commands([Command::new(cli::sync_command(), "configure", cli::sync)])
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
