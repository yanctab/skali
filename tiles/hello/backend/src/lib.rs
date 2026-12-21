//! The `hello` tile. See the tile spec in `../../README.md`.

use skali_module_api::{Module, Permission, Rule, Tile};

pub fn module() -> Module {
    Module::new("hello")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("hello")
                .title("Hello")
                .description("A demo tile that shows skali is running")
                .icon("hand")
                .available_with("hello.read")
                .route("/hello"),
        )
        .permissions([Permission::new("read", Rule::Public)])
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
