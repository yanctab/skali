//! The `context` module. See the tile spec in `../../README.md`.

use skali_module_api::{Module, Permission, Route, Rule, Tile, Visibility};

mod api;
mod repo;
mod source;

pub fn module() -> Module {
    Module::new("context")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("context-admin")
                .title("Context settings")
                .description("Set up where the library comes from")
                .icon("library")
                .available_with("context.configure")
                .route("/context/admin")
                .visibility(Visibility::Hidden),
        )
        // Any logged-in user by rule: it is the grant of the tile that
        // decides, and the one of `context-admin` is left to admins.
        .permissions([Permission::new("configure", Rule::LoggedIn).tile("context-admin")])
        .routes([
            Route::get("/admin/source", "configure", api::get_source),
            Route::put("/admin/source", "configure", api::put_source),
            Route::get("/admin/source/defaults", "configure", api::defaults),
        ])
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
