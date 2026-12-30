//! The `context` module. See the tile spec in `../../README.md`.

use std::sync::Arc;

use skali_module_api::axum::extract::DefaultBodyLimit;
use skali_module_api::axum::handler::Handler;
use skali_module_api::axum::Extension;
use skali_module_api::{Command, Module, Permission, Route, Rule, Tile, Visibility};

/// The SQL that says whether a page may be out of date: fetched more than
/// twice its section's interval ago. A query that has it selects `fetched` and
/// the section's `interval`, which it joins for pages of the site only: an
/// uploaded document is never stale.
macro_rules! stale {
    () => {
        "coalesce(now() - fetched > 2 * CASE interval
             WHEN '1d' THEN interval '1 day'
             WHEN '7d' THEN interval '7 days'
             WHEN '30d' THEN interval '30 days'
         END, false)"
    };
}

mod api;
mod chunk;
mod cli;
mod convert;
mod crawl;
mod documents;
mod due;
mod extract;
mod library;
mod links;
mod office;
mod pdf;
mod plain;
mod process;
mod repo;
mod run;
mod running;
mod search;
mod source;
mod status;
mod store;
mod tick;
mod tools;

pub use convert::Converting;

pub fn module() -> Module {
    module_with(Converting::default())
}

/// The module with conversion set up otherwise than [`module`] has it, as a
/// test of its limits needs.
pub fn module_with(converting: Converting) -> Module {
    let converter = Arc::new(convert::Converter::new(converting));
    Module::new("context")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("context-admin")
                .title("Context settings")
                .description("Set up where the library comes from")
                .title_in("sv", "Biblioteksinställningar")
                .description_in("sv", "Ställ in varifrån biblioteket kommer")
                .icon("library")
                .available_with("context.configure")
                .route("/context/admin")
                .visibility(Visibility::Hidden),
        )
        .tile(
            Tile::new("context-search")
                .title("Context search")
                .description("Search the library and read its pages")
                .title_in("sv", "Bibliotekssök")
                .description_in("sv", "Sök i biblioteket och läs dess sidor")
                .icon("search")
                .available_with("context.search")
                .route("/context/search"),
        )
        // No page: the tile is who may read the library over MCP
        .tile(
            Tile::new("context")
                .title("Context library")
                .description("Who may read the library with their own LLM")
                .title_in("sv", "Bibliotek")
                .description_in("sv", "Vem som får läsa biblioteket med sin egen LLM")
                .icon("book-open")
                .available_with("context.read"),
        )
        // Any logged-in user by rule where the panel is used: it is the grant
        // of the tile that decides. Reading may be granted to the public.
        .permissions([
            Permission::new("configure", Rule::LoggedIn).tile("context-admin"),
            Permission::new("search", Rule::LoggedIn).tile("context-search"),
            Permission::new("read", Rule::Public).tile("context"),
        ])
        .routes([
            Route::get("/admin/source", "configure", api::get_source),
            Route::put("/admin/source", "configure", api::put_source),
            Route::delete("/admin/source", "configure", api::delete_source),
            Route::get("/admin/source/defaults", "configure", api::defaults),
            Route::post("/admin/crawl", "configure", api::crawl_now),
            Route::get("/admin/runs", "configure", api::runs),
            Route::get("/admin/pages", "configure", api::pages),
            Route::get("/admin/pages/{id}", "configure", api::page),
            Route::post(
                "/admin/documents/convert",
                "configure",
                // axum's own limit of 2 MB is too small for a file
                api::convert_document
                    .layer(Extension(converter))
                    .layer(DefaultBodyLimit::max(convert::MOST_FILE_BYTES)),
            ),
            Route::get("/admin/documents", "configure", api::documents),
            Route::post(
                "/admin/documents",
                "configure",
                // Room for the largest text as JSON writes it
                api::add_document.layer(DefaultBodyLimit::max(api::MOST_ADD_BYTES)),
            ),
            Route::get("/admin/documents/{id}", "configure", api::document),
            Route::put(
                "/admin/documents/{id}",
                "configure",
                api::put_document.layer(DefaultBodyLimit::max(api::MOST_ADD_BYTES)),
            ),
            Route::delete("/admin/documents/{id}", "configure", api::delete_document),
            Route::get("/search", "search", api::search_pages),
            // The admin's reader, for who may search
            Route::get("/pages/{id}", "search", api::page),
        ])
        .commands([
            Command::new(cli::crawl_command(), "configure", cli::crawl),
            Command::new(cli::search_command(), "search", cli::search),
            Command::new(cli::status_command(), "configure", cli::status),
        ])
        .tools([
            tools::search_context(),
            tools::list_documents(),
            tools::get_document(),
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
