//! `skali describe`: what this build contains. Agents and tools read the
//! JSON form instead of relying on prose that can go stale.

use serde::Serialize;
use skali_module_api::{Method, Migration, Module, Rule, ScopeType, Tile, Visibility};

use crate::http::{platform_route_list, RouteRule};
use crate::language::Language;
use crate::migrate::{checksum, platform_migrations};
use crate::{Build, PanelLayout, TileEntry};

#[derive(Debug, Serialize)]
pub struct Description<'a> {
    pub name: &'static str,
    pub version: &'static str,
    pub variant: &'static str,
    /// The panel's layout as built in, and the config file it came from.
    pub panel: PanelLayout,
    pub panel_file: &'static str,
    /// The languages the server knows, as codes.
    pub languages: Vec<&'static str>,
    /// The platform's own migrations; a module's are listed with the module.
    pub migrations: Vec<MigrationView>,
    pub modules: Vec<ModuleView<'a>>,
    /// The platform's own routes; a module's are listed with the module.
    pub routes: Vec<PlatformRouteView>,
}

#[derive(Debug, Serialize)]
pub struct PlatformRouteView {
    pub method: String,
    pub path: &'static str,
    /// Who may call the route.
    pub rule: RouteRule,
}

/// A module as `describe` shows it: the descriptor, each permission with
/// its full name and the tile it belongs to, the routes with their full
/// paths, the commands as they are typed, the MCP tools, whether there is
/// a tick, and the role names the rules use.
#[derive(Debug, Serialize)]
pub struct ModuleView<'a> {
    pub id: &'a str,
    pub version: &'a str,
    pub tiles: &'a [Tile],
    pub permissions: Vec<PermissionView<'a>>,
    pub scope_types: &'a [ScopeType],
    pub migrations: Vec<MigrationView>,
    pub routes: Vec<RouteView>,
    pub commands: Vec<CommandView>,
    pub tools: Vec<ToolView<'a>>,
    /// Whether `skali tick` calls the module.
    pub tick: bool,
    /// The offers of other modules it cannot do without (ADR 0036).
    pub needs: &'a [String],
    /// What it offers other modules.
    pub offers: Vec<&'a str>,
    pub roles: Vec<&'a str>,
}

#[derive(Debug, Serialize)]
pub struct MigrationView {
    pub version: u32,
    pub description: String,
    /// What `skali migrate` records, and compares with when it runs again.
    pub checksum: String,
}

#[derive(Debug, Serialize)]
pub struct PermissionView<'a> {
    pub action: &'a str,
    /// The full name: `<module id>.<action>`.
    pub name: String,
    pub rule: &'a Rule,
    /// The tile that has to be granted for this action; none means the
    /// action is for admins only.
    pub tile: Option<&'a str>,
}

#[derive(Debug, Serialize)]
pub struct RouteView {
    pub method: Method,
    /// The path as served: `/api/modules/<module id><path>`.
    pub path: String,
    /// The full name of the permission that guards the route.
    pub permission: String,
}

#[derive(Debug, Serialize)]
pub struct CommandView {
    /// What follows `skali`: `<module id> <command> ...`.
    pub command: String,
    /// The full name of the permission that guards the command.
    pub permission: String,
}

#[derive(Debug, Serialize)]
pub struct ToolView<'a> {
    pub name: &'a str,
    pub description: &'a str,
    /// The full name of the permission that guards the tool.
    pub permission: String,
    pub read_only: bool,
}

pub fn describe(build: Build, modules: &[Module], panel: PanelLayout) -> Description<'_> {
    Description {
        name: "skali",
        version: env!("CARGO_PKG_VERSION"),
        variant: build.variant,
        panel,
        panel_file: build.panel_file,
        languages: Language::ALL.map(Language::code).to_vec(),
        migrations: migration_views(&platform_migrations()),
        modules: modules.iter().map(view).collect(),
        routes: platform_route_list()
            .into_iter()
            .map(|route| PlatformRouteView {
                method: route.method.to_string(),
                path: route.path,
                rule: route.rule,
            })
            .collect(),
    }
}

fn migration_views(migrations: &[Migration]) -> Vec<MigrationView> {
    migrations
        .iter()
        .map(|migration| MigrationView {
            version: migration.version,
            description: migration.description.clone(),
            checksum: checksum(&migration.sql),
        })
        .collect()
}

fn view(module: &Module) -> ModuleView<'_> {
    ModuleView {
        id: &module.id,
        version: &module.version,
        tiles: &module.tiles,
        permissions: module
            .permissions
            .iter()
            .map(|permission| {
                let name = module.permission_name(&permission.action);
                PermissionView {
                    action: &permission.action,
                    tile: module.tile_of(&name).map(|tile| tile.id.as_str()),
                    name,
                    rule: &permission.rule,
                }
            })
            .collect(),
        scope_types: &module.scope_types,
        migrations: migration_views(&module.migrations),
        routes: module
            .routes
            .iter()
            .map(|route| RouteView {
                method: route.method,
                path: format!("/api/modules/{}{}", module.id, route.path),
                permission: module.permission_name(&route.permission),
            })
            .collect(),
        commands: module
            .commands
            .iter()
            .flat_map(|command| {
                let permission = module.permission_name(&command.permission);
                typed(&module.id, &command.clap)
                    .into_iter()
                    .map(move |command| CommandView {
                        command,
                        permission: permission.clone(),
                    })
            })
            .collect(),
        tools: module
            .tools
            .iter()
            .map(|tool| ToolView {
                name: &tool.name,
                description: &tool.description,
                permission: module.permission_name(&tool.permission),
                read_only: tool.read_only,
            })
            .collect(),
        tick: module.tick.is_some(),
        needs: &module.needs,
        offers: module.offers.iter().map(|offer| offer.name()).collect(),
        roles: module.roles(),
    }
}

/// Every way to type `command` after `before`: one line per subcommand
/// that has none of its own.
fn typed(before: &str, command: &clap::Command) -> Vec<String> {
    let name = format!("{before} {}", command.get_name());
    if !command.has_subcommands() {
        return vec![name];
    }
    command
        .get_subcommands()
        .flat_map(|subcommand| typed(&name, subcommand))
        .collect()
}

pub fn as_text(description: &Description) -> String {
    let mut out = format!(
        "skali {} (variant: {})\n",
        description.version, description.variant
    );
    panel_as_text(&mut out, &description.panel, description.panel_file);
    if description.modules.is_empty() {
        out.push_str("no tiles in this build\n");
    }
    for module in &description.modules {
        out.push_str(&format!("\n{} {}\n", module.id, module.version));
        for tile in module.tiles {
            out.push_str(&format!("  tile        {} ({})\n", tile.id, tile.title));
            for (field, texts) in [("title", &tile.titles), ("description", &tile.descriptions)] {
                for (code, text) in texts {
                    out.push_str(&format!("    {:<16}{text}\n", format!("{field} {code}")));
                }
            }
        }
        for permission in &module.permissions {
            let tile = match permission.tile {
                Some(tile) => format!("tile {tile}"),
                None => "admins only".to_string(),
            };
            out.push_str(&format!("  permission  {} ({tile})\n", permission.name));
        }
        for route in &module.routes {
            out.push_str(&format!(
                "  route       {} {} ({})\n",
                route.method, route.path, route.permission
            ));
        }
        for command in &module.commands {
            out.push_str(&format!(
                "  command     {} ({})\n",
                command.command, command.permission
            ));
        }
        for tool in &module.tools {
            let read_only = if tool.read_only { ", read-only" } else { "" };
            out.push_str(&format!(
                "  tool        {} ({}{read_only}): {}\n",
                tool.name, tool.permission, tool.description
            ));
        }
        if module.tick {
            out.push_str("  tick        run by skali tick\n");
        }
        for need in module.needs {
            out.push_str(&format!("  needs       {need}\n"));
        }
        for offer in &module.offers {
            out.push_str(&format!("  offers      {offer}\n"));
        }
        for scope_type in module.scope_types {
            out.push_str(&format!(
                "  scope type  {} ({})\n",
                scope_type.id, scope_type.title
            ));
        }
        for role in &module.roles {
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

fn panel_as_text(out: &mut String, panel: &PanelLayout, file: &str) {
    out.push_str(&format!("\npanel {} (from {file})\n", panel.name));
    if let Some(language) = panel.language {
        out.push_str(&format!("  language {}\n", language.code()));
    }
    let header = &panel.header;
    let shown = if header.shown { "shown" } else { "not shown" };
    out.push_str(&format!("  header ({shown})\n"));
    for (field, text) in [
        ("label", &header.label),
        ("heading", &header.heading),
        ("description", &header.description),
    ] {
        if let Some(text) = text {
            out.push_str(&format!("    {field} {text}\n"));
        }
    }
    let line = |tile: &TileEntry| match tile.visibility {
        Some(Visibility::Locked) => format!("tile {} (locked)", tile.id),
        Some(Visibility::Hidden) => format!("tile {} (hidden)", tile.id),
        None => format!("tile {}", tile.id),
    };
    for tile in &panel.tiles {
        out.push_str(&format!("  {}\n", line(tile)));
    }
    for section in &panel.sections {
        out.push_str(&format!("  section {}\n", section.title));
        for tile in &section.tiles {
            out.push_str(&format!("    {}\n", line(tile)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skali_module_api::{
        clap, Command, Migration, Permission, Route, Rule, ScopeType, Tile, Tool,
    };

    fn build(variant: &'static str) -> Build {
        Build {
            variant,
            panel: b"",
            panel_file: "/repo/panel-demo.json",
        }
    }

    fn layout() -> PanelLayout {
        crate::panel_config::parse(
            br#"{"name": "Example Club",
                 "header": {"heading": "Welcome", "shown": false},
                 "sections": [{"title": "Games",
                               "tiles": [{"id": "hello", "visibility": "hidden"}]}]}"#,
            &["hello"],
        )
        .expect("a valid config")
    }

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
        let json = serde_json::to_value(describe(build("demo"), &modules, layout())).unwrap();
        assert_eq!(json["name"], "skali");
        assert_eq!(json["variant"], "demo");
        assert_eq!(json["modules"][0]["id"], "hello");
        assert_eq!(json["modules"][0]["tiles"][0]["id"], "hello");
        assert_eq!(json["modules"][0]["permissions"][0]["action"], "read");
    }

    #[test]
    fn the_text_lists_permissions_by_their_full_name() {
        let modules = modules();
        let text = as_text(&describe(build("demo"), &modules, layout()));
        assert!(text.contains("(variant: demo)"), "{text}");
        assert!(text.contains("permission  hello.read"), "{text}");
    }

    #[test]
    fn the_json_lists_migrations_without_their_sql() {
        let modules = modules();
        let json = serde_json::to_value(describe(build("demo"), &modules, layout())).unwrap();
        assert_eq!(json["modules"][0]["migrations"][0]["version"], 1);
        assert_eq!(
            json["modules"][0]["migrations"][0]["description"],
            "create tables"
        );
        assert!(!json.to_string().contains("secret_sql"));
    }

    #[test]
    fn the_json_lists_the_platforms_and_each_modules_migrations_with_a_checksum() {
        let modules = modules();
        let json = serde_json::to_value(describe(build("demo"), &modules, layout())).unwrap();
        assert_eq!(
            json["modules"][0]["migrations"][0]["checksum"]
                .as_str()
                .map(str::len),
            Some(64)
        );
        assert_eq!(json["migrations"][0]["version"], 1);
        assert_eq!(
            json["migrations"][0]["description"],
            "create the migration history"
        );
        assert_eq!(
            json["migrations"][0]["checksum"].as_str().map(str::len),
            Some(64)
        );
    }

    /// One tile with a Swedish title and description, and one without.
    fn modules_with_swedish() -> Vec<Module> {
        vec![Module::new("hello")
            .tile(
                Tile::new("hello")
                    .title("Hello")
                    .description("Says hello")
                    .title_in("sv", "Hej")
                    .description_in("sv", "Säger hej"),
            )
            .tile(Tile::new("plain").title("Plain"))]
    }

    #[test]
    fn the_json_gives_every_language_of_a_tiles_texts_and_nothing_more_for_one_without() {
        let modules = modules_with_swedish();
        let json = serde_json::to_value(describe(build("demo"), &modules, layout())).unwrap();
        let tiles = &json["modules"][0]["tiles"];
        let without = tiles[1].as_object().unwrap();
        assert_eq!(
            (
                &tiles[0]["title"],
                &tiles[0]["titles"],
                &tiles[0]["descriptions"],
                without.contains_key("titles") || without.contains_key("descriptions"),
            ),
            (
                &serde_json::json!("Hello"),
                &serde_json::json!({ "sv": "Hej" }),
                &serde_json::json!({ "sv": "Säger hej" }),
                false
            )
        );
    }

    #[test]
    fn the_text_lists_the_other_languages_of_a_tile() {
        let modules = modules_with_swedish();
        let text = as_text(&describe(build("demo"), &modules, layout()));
        assert!(
            text.contains(
                "  tile        hello (Hello)\n    title sv        Hej\n    description sv  Säger hej\n  tile        plain (Plain)\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn the_text_lists_migrations() {
        let modules = modules();
        let text = as_text(&describe(build("demo"), &modules, layout()));
        assert!(text.contains("migration   1 create tables"), "{text}");
        assert!(!text.contains("secret_sql"), "{text}");
    }

    #[test]
    fn a_build_without_tiles_says_so() {
        let text = as_text(&describe(build("empty"), &[], layout()));
        assert!(text.contains("no tiles in this build"), "{text}");
    }

    #[test]
    fn the_json_lists_scope_types_and_roles() {
        let modules = modules();
        let json = serde_json::to_value(describe(build("demo"), &modules, layout())).unwrap();
        assert_eq!(json["modules"][0]["scope_types"][0]["id"], "team");
        assert_eq!(json["modules"][0]["roles"][0], "coach");
    }

    #[test]
    fn the_text_lists_scope_types_and_roles() {
        let modules = modules();
        let text = as_text(&describe(build("demo"), &modules, layout()));
        assert!(text.contains("scope type  team (Team)"), "{text}");
        assert!(text.contains("role        coach"), "{text}");
    }

    async fn nothing() {}

    fn games() -> Vec<Module> {
        vec![Module::new("games")
            .tile(Tile::new("games").available_with("games.read"))
            .tile(Tile::new("games-admin").available_with("games.configure"))
            .permissions([
                Permission::new("read", Rule::LoggedIn).tile("games"),
                Permission::new("configure", Rule::LoggedIn).tile("games-admin"),
            ])
            .routes([
                Route::get("/list", "read", nothing),
                Route::put("/schedule", "configure", nothing),
            ])
            .commands([Command::new(
                clap::Command::new("seasons")
                    .subcommand(clap::Command::new("list"))
                    .subcommand(clap::Command::new("add")),
                "configure",
                |_, _| async { Ok(String::new()) },
            )])]
    }

    #[test]
    fn the_json_lists_each_route_with_method_full_path_and_full_permission_name() {
        let modules = games();
        let json = serde_json::to_value(describe(build("demo"), &modules, layout())).unwrap();
        assert_eq!(
            json["modules"][0]["routes"],
            serde_json::json!([
                { "method": "GET", "path": "/api/modules/games/list", "permission": "games.read" },
                {
                    "method": "PUT",
                    "path": "/api/modules/games/schedule",
                    "permission": "games.configure"
                }
            ])
        );
    }

    #[test]
    fn the_json_gives_the_tile_of_each_permission_also_when_it_was_not_named() {
        let (one, two) = (modules(), games());
        let tiles = |modules: &[Module]| {
            let json = serde_json::to_value(describe(build("demo"), modules, layout())).unwrap();
            json["modules"][0]["permissions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|permission| (permission["name"].clone(), permission["tile"].clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            (tiles(&one), tiles(&two)),
            (
                vec![
                    ("hello.read".into(), "hello".into()),
                    ("hello.edit".into(), "hello".into())
                ],
                vec![
                    ("games.read".into(), "games".into()),
                    ("games.configure".into(), "games-admin".into())
                ]
            )
        );
    }

    #[test]
    fn the_text_lists_routes_and_the_tile_of_each_permission() {
        let modules = games();
        let text = as_text(&describe(build("demo"), &modules, layout()));
        assert!(
            text.contains("permission  games.configure (tile games-admin)"),
            "{text}"
        );
        assert!(
            text.contains("route       PUT /api/modules/games/schedule (games.configure)"),
            "{text}"
        );
    }

    #[test]
    fn the_json_lists_each_command_as_it_is_typed_with_its_permission() {
        let modules = games();
        let json = serde_json::to_value(describe(build("demo"), &modules, layout())).unwrap();
        assert_eq!(
            json["modules"][0]["commands"],
            serde_json::json!([
                { "command": "games seasons list", "permission": "games.configure" },
                { "command": "games seasons add", "permission": "games.configure" }
            ])
        );
    }

    #[test]
    fn the_text_lists_commands() {
        let modules = games();
        let text = as_text(&describe(build("demo"), &modules, layout()));
        assert!(
            text.contains("command     games seasons add (games.configure)"),
            "{text}"
        );
    }

    #[test]
    fn a_module_with_a_tick_says_so_in_both_forms() {
        let modules: Vec<Module> = games()
            .into_iter()
            .map(|module| module.tick(|_| async { Ok(()) }))
            .collect();
        let description = describe(build("demo"), &modules, layout());
        let json = serde_json::to_value(&description).unwrap();
        let text = as_text(&description);
        assert_eq!(json["modules"][0]["tick"], true);
        assert!(
            text.contains("\n  tick        run by skali tick\n"),
            "{text}"
        );
    }

    struct Roster;

    impl skali_module_api::Offer for Roster {
        const NAME: &'static str = "teams.roster";
        type Answer = ();
    }

    #[test]
    fn what_a_module_needs_and_offers_is_listed_in_both_forms() {
        let modules = [
            Module::new("calendar").needs(Roster),
            Module::new("teams").offers(Roster, |_| async { Ok(()) }),
        ];
        let description = describe(build("demo"), &modules, layout());
        let json = serde_json::to_value(&description).unwrap();
        let text = as_text(&description);
        assert_eq!(
            (&json["modules"][0]["needs"], &json["modules"][1]["offers"]),
            (
                &serde_json::json!(["teams.roster"]),
                &serde_json::json!(["teams.roster"])
            )
        );
        assert!(
            text.contains("\n  needs       teams.roster\n")
                && text.contains("\n  offers      teams.roster\n"),
            "{text}"
        );
    }

    fn with_a_tool() -> Vec<Module> {
        let tool = Tool::new(
            "list_games",
            "Lists the games",
            serde_json::json!({ "type": "object" }),
            "read",
            |_, _| async { Ok(serde_json::Value::Null) },
        );
        games()
            .into_iter()
            .map(|module| module.tools([tool.clone().read_only()]))
            .collect()
    }

    #[test]
    fn the_json_and_the_text_list_each_tool() {
        let modules = with_a_tool();
        let description = describe(build("demo"), &modules, layout());
        let text = as_text(&description);
        let json = serde_json::to_value(description).unwrap();
        assert_eq!(
            (
                json["modules"][0]["tools"].clone(),
                text.contains("tool        list_games (games.read, read-only): Lists the games\n")
            ),
            (
                serde_json::json!([{
                    "name": "list_games",
                    "description": "Lists the games",
                    "permission": "games.read",
                    "read_only": true
                }]),
                true
            ),
            "{text}"
        );
    }

    #[test]
    fn the_json_has_the_panel_layout_and_the_file_it_came_from() {
        let json = serde_json::to_value(describe(build("demo"), &modules(), layout())).unwrap();
        assert_eq!(json["panel_file"], "/repo/panel-demo.json");
        assert_eq!(json["panel"], serde_json::to_value(layout()).unwrap());
    }

    #[test]
    fn the_text_shows_the_panel_layout() {
        let modules = modules();
        let text = as_text(&describe(build("demo"), &modules, layout()));
        assert!(
            text.contains(
                "panel Example Club (from /repo/panel-demo.json)\n  \
                 header (not shown)\n    \
                 heading Welcome\n  \
                 section Games\n    \
                 tile hello (hidden)\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn the_text_shows_the_panel_configs_language() {
        let panel =
            crate::panel_config::parse(br#"{"name": "Example Club", "language": "sv"}"#, &[])
                .expect("a valid config");
        let modules = modules();
        let text = as_text(&describe(build("demo"), &modules, panel));
        assert!(
            text.contains("panel Example Club (from /repo/panel-demo.json)\n  language sv\n"),
            "{text}"
        );
    }

    #[test]
    fn the_languages_the_server_knows_are_listed() {
        let json = serde_json::to_value(describe(build("demo"), &[], layout())).unwrap();
        assert_eq!(json["languages"], serde_json::json!(["en", "sv"]));
    }
}
