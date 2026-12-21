//! `skali describe`: what this build contains. Agents and tools read the
//! JSON form instead of relying on prose that can go stale.

use serde::Serialize;
use skali_module_api::Module;

use crate::Build;

#[derive(Debug, Serialize)]
pub struct Description<'a> {
    pub name: &'static str,
    pub version: &'static str,
    pub variant: &'static str,
    pub modules: Vec<ModuleView<'a>>,
}

/// A module as `describe` shows it: the descriptor plus the role names
/// its rules use.
#[derive(Debug, Serialize)]
pub struct ModuleView<'a> {
    #[serde(flatten)]
    pub module: &'a Module,
    pub roles: Vec<&'a str>,
}

pub fn describe(build: Build, modules: &[Module]) -> Description<'_> {
    Description {
        name: "skali",
        version: env!("CARGO_PKG_VERSION"),
        variant: build.variant,
        modules: modules
            .iter()
            .map(|module| ModuleView {
                module,
                roles: module.roles(),
            })
            .collect(),
    }
}

pub fn as_text(description: &Description) -> String {
    let mut out = format!(
        "skali {} (variant: {})\n",
        description.version, description.variant
    );
    if description.modules.is_empty() {
        out.push_str("no tiles in this build\n");
    }
    for view in &description.modules {
        let module = view.module;
        out.push_str(&format!("\n{} {}\n", module.id, module.version));
        for tile in &module.tiles {
            out.push_str(&format!("  tile        {} ({})\n", tile.id, tile.title));
        }
        for permission in &module.permissions {
            out.push_str(&format!(
                "  permission  {}\n",
                module.permission_name(&permission.action)
            ));
        }
        for scope_type in &module.scope_types {
            out.push_str(&format!(
                "  scope type  {} ({})\n",
                scope_type.id, scope_type.title
            ));
        }
        for role in &view.roles {
            out.push_str(&format!("  role        {role}\n"));
        }
        for migration in &module.migrations {
            out.push_str(&format!(
                "  migration   {} {}\n",
                migration.version, migration.description
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use skali_module_api::{Migration, Permission, Rule, ScopeType, Tile};

    fn modules() -> Vec<Module> {
        vec![Module::new("hello")
            .version("0.1.0")
            .tile(
                Tile::new("hello")
                    .title("Hello")
                    .available_with("hello.read"),
            )
            .scope_types([ScopeType::new("team", "Team")])
            .permissions([
                Permission::new("read", Rule::Public),
                Permission::new("edit", Rule::scoped("coach", "team")),
            ])
            .migrations([Migration::new(
                1,
                "create tables",
                "CREATE TABLE secret_sql ();",
            )])]
    }

    #[test]
    fn the_json_names_the_variant_and_lists_the_tiles() {
        let modules = modules();
        let json = serde_json::to_value(describe(Build { variant: "demo" }, &modules)).unwrap();
        assert_eq!(json["name"], "skali");
        assert_eq!(json["variant"], "demo");
        assert_eq!(json["modules"][0]["id"], "hello");
        assert_eq!(json["modules"][0]["tiles"][0]["id"], "hello");
        assert_eq!(json["modules"][0]["permissions"][0]["action"], "read");
    }

    #[test]
    fn the_text_lists_permissions_by_their_full_name() {
        let modules = modules();
        let text = as_text(&describe(Build { variant: "demo" }, &modules));
        assert!(text.contains("(variant: demo)"), "{text}");
        assert!(text.contains("permission  hello.read"), "{text}");
    }

    #[test]
    fn the_json_lists_migrations_without_their_sql() {
        let modules = modules();
        let json = serde_json::to_value(describe(Build { variant: "demo" }, &modules)).unwrap();
        assert_eq!(json["modules"][0]["migrations"][0]["version"], 1);
        assert_eq!(
            json["modules"][0]["migrations"][0]["description"],
            "create tables"
        );
        assert!(!json.to_string().contains("secret_sql"));
    }

    #[test]
    fn the_text_lists_migrations() {
        let modules = modules();
        let text = as_text(&describe(Build { variant: "demo" }, &modules));
        assert!(text.contains("migration   1 create tables"), "{text}");
        assert!(!text.contains("secret_sql"), "{text}");
    }

    #[test]
    fn a_build_without_tiles_says_so() {
        let text = as_text(&describe(Build { variant: "empty" }, &[]));
        assert!(text.contains("no tiles in this build"), "{text}");
    }

    #[test]
    fn the_json_lists_scope_types_and_roles() {
        let modules = modules();
        let json = serde_json::to_value(describe(Build { variant: "demo" }, &modules)).unwrap();
        assert_eq!(json["modules"][0]["scope_types"][0]["id"], "team");
        assert_eq!(json["modules"][0]["roles"][0], "coach");
    }

    #[test]
    fn the_text_lists_scope_types_and_roles() {
        let modules = modules();
        let text = as_text(&describe(Build { variant: "demo" }, &modules));
        assert!(text.contains("scope type  team (Team)"), "{text}");
        assert!(text.contains("role        coach"), "{text}");
    }
}
