//! The `hello` tile. See the tile spec in `../../README.md`.

use skali_module_api::{Module, Permission, Route, Rule, Tile, Visibility};

mod api;
mod repo;

pub fn module() -> Module {
    Module::new("hello")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("hello")
                .title("Hello")
                .description("A demo tile that shows skali is running")
                .title_in("sv", "Hej")
                .description_in("sv", "En demotile som visar att skali körs")
                .icon("hand")
                .available_with("hello.read")
                .route("/hello"),
        )
        .tile(
            Tile::new("hello-admin")
                .title("Hello settings")
                .description("Set the greeting the Hello tile shows")
                .title_in("sv", "Inställningar för Hej")
                .description_in("sv", "Välj vilken hälsning tilen Hej visar")
                .icon("settings")
                .available_with("hello.write")
                .route("/hello/admin")
                .visibility(Visibility::Hidden),
        )
        .permissions([
            Permission::new("read", Rule::Public).tile("hello"),
            // Any logged-in user by rule: it is the grant of `hello-admin`,
            // left to admins, that keeps others out.
            Permission::new("write", Rule::LoggedIn).tile("hello-admin"),
        ])
        .routes([
            Route::get("/greeting", "read", api::read),
            Route::put("/greeting", "write", api::write),
            // What the admin page reads: refused to those who may not write,
            // so that the page is refused as a whole (ADR 0014).
            Route::get("/admin/greeting", "write", api::read),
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
