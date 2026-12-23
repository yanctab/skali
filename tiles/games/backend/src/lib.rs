//! The `games` tile. See the tile spec in `../../README.md`.

use skali_module_api::{Module, Permission, Route, Rule, Tile};

mod api;
mod season;

pub fn module() -> Module {
    Module::new("games")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("games")
                .title("games")
                .available_with("games.read")
                .route("/games"),
        )
        .permissions([Permission::new("read", Rule::Public)])
        .routes([Route::get("/about", "read", api::about)])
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
