//! Checks the set of tiles a build was given. Run at every start, so a
//! mistake in a tile stops the program with a clear message.

use std::collections::{HashMap, HashSet};

use skali_module_api::{Module, Rule, ADMIN_ROLE, PLATFORM_ID};

use crate::auth::audit::PLATFORM_ACTION_PARTS;
use crate::language::Language;

/// Returns every problem found; an empty list means the set is valid.
pub fn validate(modules: &[Module]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut module_ids = HashSet::new();
    let mut tile_ids = HashSet::new();
    // Over MCP all modules share the tool names: the name and who has it
    let mut tool_names = HashMap::new();
    let platform_commands = crate::platform_commands();
    let offered: HashSet<&str> = modules
        .iter()
        .flat_map(|module| &module.offers)
        .map(|offer| offer.name())
        .collect();

    for module in modules {
        for need in module
            .needs
            .iter()
            .filter(|need| !offered.contains(need.as_str()))
        {
            problems.push(unmet(modules, &module.id, need));
        }
        for offer in &module.offers {
            let name = offer.name();
            if name
                .strip_prefix(&module.id)
                .is_none_or(|rest| !rest.starts_with('.'))
            {
                problems.push(format!(
                    "{}: offers '{name}', whose name must start with '{}.'",
                    module.id, module.id
                ));
            }
        }
        if !is_module_id(&module.id) {
            problems.push(format!(
                "module id '{}' must be lowercase letters and digits, starting with a letter",
                module.id
            ));
        }
        if module.id == PLATFORM_ID || module.id == "public" || module.id.starts_with("pg_") {
            problems.push(format!(
                "module id '{}' is reserved; it clashes with a database schema",
                module.id
            ));
        }
        let id = &module.id;
        let command = platform_commands
            .contains(id)
            .then(|| "has a command of that name".to_string());
        let audited = PLATFORM_ACTION_PARTS
            .contains(&id.as_str())
            .then(|| format!("writes audit entries named '{id}.*'"));
        let reasons: Vec<String> = command.into_iter().chain(audited).collect();
        if !reasons.is_empty() {
            problems.push(format!(
                "module id '{id}' is reserved: skali {}",
                reasons.join(" and ")
            ));
        }
        if !module_ids.insert(module.id.as_str()) {
            problems.push(format!(
                "module id '{}' is used by more than one tile crate",
                module.id
            ));
        }

        let mut versions = HashSet::new();
        let mut previous: Option<u32> = None;
        for migration in &module.migrations {
            let version = migration.version;
            if !versions.insert(version) {
                problems.push(format!(
                    "{}: migration {version} is declared twice",
                    module.id
                ));
            } else if let Some(before) = previous.filter(|&before| version < before) {
                problems.push(format!(
                    "{}: migration {version} must have a higher version than migration {before} before it",
                    module.id
                ));
            }
            previous = Some(previous.map_or(version, |before| before.max(version)));
            if migration.sql.trim().is_empty() {
                problems.push(format!("{}: migration {version} has no SQL", module.id));
            }
            let description = &migration.description;
            if description.trim().is_empty()
                || description.trim() != description
                || description.contains('\n')
            {
                problems.push(format!(
                    "{}: migration {version} description must be one line of text",
                    module.id
                ));
            }
        }

        for tile in &module.tiles {
            for (field, texts) in [("title", &tile.titles), ("description", &tile.descriptions)] {
                for code in texts.keys() {
                    if Language::from_code(code).is_none() {
                        problems.push(format!(
                            "{}: tile '{}' has a {field} in the unknown language '{code}'",
                            module.id, tile.id
                        ));
                    }
                }
            }
        }

        let mut scope_type_ids = HashSet::new();
        for scope_type in &module.scope_types {
            if !is_scope_type_id(&scope_type.id) {
                problems.push(format!(
                    "{}: scope type id '{}' must be lowercase letters, digits and underscores, starting with a letter",
                    module.id, scope_type.id
                ));
            }
            scope_type_ids.insert(scope_type.id.as_str());
        }

        let mut actions = HashSet::new();
        for permission in &module.permissions {
            if !is_action(&permission.action) {
                problems.push(format!(
                    "{}: action '{}' must be dot-separated lowercase words, for example 'match.read'",
                    module.id, permission.action
                ));
            }
            match &permission.rule {
                Rule::Role { role } | Rule::Scoped { role, .. } if role == ADMIN_ROLE => {
                    problems.push(format!(
                        "{}: action '{}' names the reserved role 'admin'",
                        module.id, permission.action
                    ));
                }
                _ => {}
            }
            if let Rule::Scoped { scope_type, .. } = &permission.rule {
                if !scope_type_ids.contains(scope_type.as_str()) {
                    problems.push(format!(
                        "{}: action '{}' is scoped to '{}', which {} does not declare as a scope type",
                        module.id, permission.action, scope_type, module.id
                    ));
                }
            }
            match &permission.tile {
                Some(tile) if !module.tiles.iter().any(|candidate| candidate.id == *tile) => {
                    problems.push(format!(
                        "{}: action '{}' belongs to tile '{}', which {} does not have",
                        module.id, permission.action, tile, module.id
                    ));
                }
                None if module.tiles.len() > 1 => problems.push(format!(
                    "{}: action '{}' must name the tile it belongs to, because {} has several tiles",
                    module.id, permission.action, module.id
                )),
                _ => {}
            }
            if !actions.insert(permission.action.as_str()) {
                problems.push(format!(
                    "{}: action '{}' is declared twice",
                    module.id, permission.action
                ));
            }
        }

        let mut routes = HashSet::new();
        for route in &module.routes {
            if !route.path.starts_with('/') {
                problems.push(format!(
                    "{}: route {} {} must have a path starting with '/'",
                    module.id, route.method, route.path
                ));
            }
            if !actions.contains(route.permission.as_str()) {
                problems.push(format!(
                    "{}: route {} {} names the permission '{}', which {} does not declare",
                    module.id, route.method, route.path, route.permission, module.id
                ));
            }
            if !routes.insert((route.method, route.path.as_str())) {
                problems.push(format!(
                    "{}: route {} {} is declared twice",
                    module.id, route.method, route.path
                ));
            }
        }

        let mut commands = HashSet::new();
        for command in &module.commands {
            let name = command.name();
            if !actions.contains(command.permission.as_str()) {
                problems.push(format!(
                    "{}: command '{name}' names the permission '{}', which {} does not declare",
                    module.id, command.permission, module.id
                ));
            }
            if !commands.insert(name) {
                problems.push(format!("{}: command '{name}' is declared twice", module.id));
            }
            // clap panics on a second subcommand of that name
            if name == "help" {
                problems.push(format!(
                    "{}: command 'help' has the name of clap's own help command",
                    module.id
                ));
            }
        }

        for tool in &module.tools {
            if !is_tool_name(&tool.name) {
                problems.push(format!(
                    "{}: tool '{}' must be 1 to 64 characters of letters, digits, '_' or '-'",
                    module.id, tool.name
                ));
            }
            if !actions.contains(tool.permission.as_str()) {
                problems.push(format!(
                    "{}: tool '{}' names the permission '{}', which {} does not declare",
                    module.id, tool.name, tool.permission, module.id
                ));
            }
            if let Some(first) = tool_names.insert(tool.name.as_str(), module.id.as_str()) {
                problems.push(format!(
                    "tool '{}' is declared by both {first} and {}; a build's modules share the tool names",
                    tool.name, module.id
                ));
            }
        }

        for tile in &module.tiles {
            if !is_tile_id(&tile.id) {
                problems.push(format!(
                    "{}: tile id '{}' must be lowercase letters, digits and hyphens, starting with a letter",
                    module.id, tile.id
                ));
            }
            if !tile_ids.insert(tile.id.as_str()) {
                problems.push(format!("tile id '{}' is used more than once", tile.id));
            }
            match &tile.available_with {
                None => problems.push(format!(
                    "{}: tile '{}' names no permission (available_with); access is denied by default",
                    module.id, tile.id
                )),
                Some(name) if module.rule_for(name).is_none() => problems.push(format!(
                    "{}: tile '{}' is available with '{}', which {} does not declare",
                    module.id, tile.id, name, module.id
                )),
                Some(name) => {
                    if let Some(owner) = module.tile_of(name).filter(|owner| owner.id != tile.id) {
                        problems.push(format!(
                            "{}: tile '{}' is available with '{}', which belongs to tile '{}'",
                            module.id, tile.id, name, owner.id
                        ));
                    }
                }
            }
        }
    }

    problems
}

/// Why the need of the module `asking` for `need` is not met. The module
/// that should offer it is the first part of its name.
fn unmet(modules: &[Module], asking: &str, need: &str) -> String {
    let owner = need.split('.').next().unwrap_or(need);
    if modules.iter().any(|module| module.id == owner) {
        return format!("{asking} needs {need}, and the module {owner} does not offer it");
    }
    format!(
        "{asking} needs {need}, and the module {owner} is not in this build: \
         add \"{owner}\" to the variant's tiles, or take out \"{asking}\""
    )
}

fn is_module_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn is_tile_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_scope_type_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// `^[A-Za-z0-9_-]{1,64}$`, which every MCP client accepts.
fn is_tool_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_action(action: &str) -> bool {
    !action.is_empty()
        && action.split('.').all(|word| {
            let mut chars = word.chars();
            chars.next().is_some_and(|c| c.is_ascii_lowercase())
                && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use skali_module_api::{
        Command, Migration, Offer, Permission, Route, Rule, ScopeType, Tile, Tool,
    };

    struct Roster;

    impl Offer for Roster {
        const NAME: &'static str = "teams.roster";
        type Answer = ();
    }

    #[test]
    fn a_need_no_module_offers_is_refused_naming_both_sides() {
        let calendar = Module::new("calendar").needs(Roster);
        assert_eq!(
            validate(&[calendar]),
            [
                "calendar needs teams.roster, and the module teams is not in this build: \
              add \"teams\" to the variant's tiles, or take out \"calendar\""
            ]
        );
    }

    #[test]
    fn a_need_the_named_module_does_not_offer_is_refused() {
        let modules = [Module::new("calendar").needs(Roster), Module::new("teams")];
        assert_eq!(
            validate(&modules),
            ["calendar needs teams.roster, and the module teams does not offer it"]
        );
    }

    #[test]
    fn a_need_that_is_offered_is_accepted() {
        let teams = Module::new("teams").offers(Roster, |_| async { Ok(()) });
        let modules = [Module::new("calendar").needs(Roster), teams];
        assert_eq!(validate(&modules), Vec::<String>::new());
    }

    #[test]
    fn an_offer_is_named_after_its_module() {
        let other = Module::new("other").offers(Roster, |_| async { Ok(()) });
        assert_eq!(
            validate(&[other]),
            ["other: offers 'teams.roster', whose name must start with 'other.'"]
        );
    }

    fn hello() -> Module {
        Module::new("hello")
            .tile(Tile::new("hello").available_with("hello.read"))
            .permissions([Permission::new("read", Rule::Public)])
    }

    fn problems_of(modules: &[Module]) -> String {
        validate(modules).join("\n")
    }

    fn tool(name: &str, permission: &str) -> Tool {
        Tool::new(
            name,
            "Finds things",
            serde_json::json!({ "type": "object" }),
            permission,
            |_, _| async { Ok(serde_json::Value::Null) },
        )
    }

    #[test]
    fn a_module_with_the_id_mcp_is_refused() {
        let problems = problems_of(&[Module::new("mcp")]);
        assert!(
            problems.contains("module id 'mcp' is reserved: skali has a command of that name"),
            "{problems}"
        );
    }

    #[test]
    fn a_tool_name_used_by_two_modules_is_refused_naming_both() {
        let other = Module::new("other")
            .tile(Tile::new("other").available_with("other.read"))
            .permissions([Permission::new("read", Rule::Public)])
            .tools([tool("find", "read")]);
        let problems = problems_of(&[hello().tools([tool("find", "read")]), other]);
        assert!(
            problems.contains("tool 'find' is declared by both hello and other"),
            "{problems}"
        );
    }

    #[test]
    fn a_tool_name_a_client_would_refuse_is_refused_naming_the_module_and_the_tool() {
        let longest = "a".repeat(64);
        let tools = [
            "",
            "find.all",
            "find all",
            "sök",
            &"a".repeat(65),
            &longest,
            "Find_all-2",
        ]
        .map(|name| tool(name, "read"));
        let problems = validate(&[hello().tools(tools)]);
        let refused = ["", "find.all", "find all", "sök", &"a".repeat(65)].map(|name| {
            format!(
                "hello: tool '{name}' must be 1 to 64 characters of letters, digits, '_' or '-'"
            )
        });
        assert_eq!(problems, refused);
    }

    #[test]
    fn a_tool_naming_an_undeclared_permission_is_refused() {
        let problems = problems_of(&[hello().tools([tool("find", "write")])]);
        assert!(
            problems.contains(
                "hello: tool 'find' names the permission 'write', which hello does not declare"
            ),
            "{problems}"
        );
    }

    #[test]
    fn a_well_formed_set_has_no_problems() {
        assert_eq!(validate(&[hello()]), Vec::<String>::new());
    }

    #[test]
    fn an_empty_set_is_valid() {
        assert_eq!(validate(&[]), Vec::<String>::new());
    }

    #[test]
    fn two_tile_crates_with_the_same_id_are_refused() {
        let problems = problems_of(&[hello(), hello()]);
        assert!(
            problems.contains("module id 'hello' is used by more than one tile crate"),
            "{problems}"
        );
    }

    #[test]
    fn a_module_id_that_is_not_a_slug_is_refused() {
        for id in ["Hello", "hello-world", "1st", "", "hello_world"] {
            let problems = problems_of(&[Module::new(id)]);
            assert!(
                problems.contains("must be lowercase letters and digits"),
                "id {id:?}: {problems}"
            );
        }
    }

    #[test]
    fn a_language_skali_does_not_know_on_a_tile_is_refused() {
        let module = Module::new("hello")
            .tile(
                Tile::new("hello")
                    .title_in("se", "Hej")
                    .description_in("SV", "Säger hej")
                    .available_with("hello.read"),
            )
            .permissions([Permission::new("read", Rule::Public)]);
        assert_eq!(
            validate(&[module]),
            [
                "hello: tile 'hello' has a title in the unknown language 'se'",
                "hello: tile 'hello' has a description in the unknown language 'SV'"
            ]
        );
    }

    #[test]
    fn a_tile_without_a_permission_is_refused() {
        let module = Module::new("hello").tile(Tile::new("hello"));
        let problems = problems_of(&[module]);
        assert!(problems.contains("names no permission"), "{problems}");
    }

    #[test]
    fn a_tile_pointing_at_an_undeclared_permission_is_refused() {
        let module = Module::new("hello").tile(Tile::new("hello").available_with("hello.write"));
        let problems = problems_of(&[module]);
        assert!(
            problems.contains("'hello.write', which hello does not declare"),
            "{problems}"
        );
    }

    #[test]
    fn a_tile_pointing_at_another_modules_permission_is_refused() {
        let other = Module::new("other")
            .tile(Tile::new("other").available_with("hello.read"))
            .permissions([Permission::new("read", Rule::Public)]);
        let problems = problems_of(&[hello(), other]);
        assert!(
            problems.contains("which other does not declare"),
            "{problems}"
        );
    }

    #[test]
    fn an_action_declared_twice_is_refused() {
        let module = Module::new("hello").permissions([
            Permission::new("read", Rule::Public),
            Permission::new("read", Rule::LoggedIn),
        ]);
        let problems = problems_of(&[module]);
        assert!(
            problems.contains("action 'read' is declared twice"),
            "{problems}"
        );
    }

    #[test]
    fn a_malformed_action_is_refused() {
        for action in ["Read", "match..read", ".read", "read.", "", "match read"] {
            let module = Module::new("hello").permissions([Permission::new(action, Rule::Public)]);
            let problems = problems_of(&[module]);
            assert!(
                problems.contains("must be dot-separated lowercase words"),
                "action {action:?}: {problems}"
            );
        }
    }

    #[test]
    fn the_same_tile_id_in_two_modules_is_refused() {
        let other = Module::new("other")
            .tile(Tile::new("hello").available_with("other.read"))
            .permissions([Permission::new("read", Rule::Public)]);
        let problems = problems_of(&[hello(), other]);
        assert!(
            problems.contains("tile id 'hello' is used more than once"),
            "{problems}"
        );
    }

    fn with_migrations(migrations: impl IntoIterator<Item = Migration>) -> Module {
        hello().migrations(migrations)
    }

    #[test]
    fn a_valid_migration_list_has_no_problems() {
        let module = with_migrations([
            Migration::new(1, "create tables", "CREATE TABLE a ();"),
            Migration::new(3, "add column", "ALTER TABLE a ADD b int;"),
        ]);
        assert_eq!(validate(&[module]), Vec::<String>::new());
    }

    #[test]
    fn a_tile_without_migrations_is_valid() {
        assert_eq!(validate(&[hello()]), Vec::<String>::new());
    }

    #[test]
    fn a_duplicate_migration_version_is_refused() {
        let module = with_migrations([
            Migration::new(1, "first", "SELECT 1;"),
            Migration::new(1, "second", "SELECT 2;"),
        ]);
        let problems = problems_of(&[module]);
        assert!(
            problems.contains("hello: migration 1 is declared twice"),
            "{problems}"
        );
    }

    #[test]
    fn a_migration_version_not_greater_than_the_previous_is_refused() {
        let module = with_migrations([
            Migration::new(2, "first", "SELECT 1;"),
            Migration::new(1, "second", "SELECT 2;"),
        ]);
        let problems = problems_of(&[module]);
        assert!(
            problems.contains(
                "hello: migration 1 must have a higher version than migration 2 before it"
            ),
            "{problems}"
        );
    }

    #[test]
    fn an_empty_or_whitespace_migration_is_refused() {
        for sql in ["", "  \n\t "] {
            let problems = problems_of(&[with_migrations([Migration::new(1, "first", sql)])]);
            assert!(
                problems.contains("hello: migration 1 has no SQL"),
                "sql {sql:?}: {problems}"
            );
        }
    }

    #[test]
    fn a_malformed_migration_description_is_refused() {
        for description in ["", "   ", "two\nlines", " padded "] {
            let problems = problems_of(&[with_migrations([Migration::new(
                1,
                description,
                "SELECT 1;",
            )])]);
            assert!(
                problems.contains("hello: migration 1 description must be one line of text"),
                "description {description:?}: {problems}"
            );
        }
    }

    #[test]
    fn the_reserved_platform_id_is_refused() {
        let problems = problems_of(&[Module::new("skali")]);
        assert!(
            problems.contains("module id 'skali' is reserved"),
            "{problems}"
        );
    }

    #[test]
    fn ids_that_clash_with_database_schemas_are_refused() {
        for id in ["public", "pg_catalog"] {
            let problems = problems_of(&[Module::new(id)]);
            assert!(
                problems.contains(&format!("module id '{id}' is reserved")),
                "id {id:?}: {problems}"
            );
        }
    }

    #[test]
    fn a_module_id_that_is_a_platform_command_is_refused() {
        for id in [
            "serve", "migrate", "seed", "admin", "describe", "tick", "mail", "help",
        ] {
            let problems = problems_of(&[Module::new(id)]);
            assert!(
                problems.contains(&format!(
                    "module id '{id}' is reserved: skali has a command of that name"
                )),
                "id {id:?}: {problems}"
            );
        }
    }

    #[test]
    fn a_command_with_an_undeclared_permission_or_a_taken_name_is_refused() {
        let command = |name: &'static str, permission| {
            Command::new(clap::Command::new(name), permission, |_, _| async {
                Ok(String::new())
            })
        };
        let module = hello().commands([
            command("show", "write"),
            command("list", "read"),
            command("list", "read"),
            command("help", "read"),
        ]);
        assert_eq!(
            validate(&[module]),
            [
                "hello: command 'show' names the permission 'write', which hello does not declare",
                "hello: command 'list' is declared twice",
                "hello: command 'help' has the name of clap's own help command",
            ]
        );
    }

    #[test]
    fn a_module_id_that_skalis_audit_entries_start_with_is_refused() {
        let problems = validate(&[Module::new("theme"), Module::new("admin")]);
        assert_eq!(
            problems,
            [
                "module id 'theme' is reserved: skali writes audit entries named 'theme.*'",
                "module id 'admin' is reserved: skali has a command of that name \
                 and writes audit entries named 'admin.*'",
            ]
        );
    }

    #[test]
    fn a_scoped_rule_naming_an_undeclared_scope_type_is_refused() {
        let module = hello().permissions([Permission::new("edit", Rule::scoped("coach", "team"))]);
        let problems = problems_of(&[module]);
        assert!(
            problems.contains(
                "hello: action 'edit' is scoped to 'team', which hello does not declare as a scope type"
            ),
            "{problems}"
        );
    }

    #[test]
    fn a_scoped_rule_naming_a_declared_scope_type_is_valid() {
        let module = hello()
            .scope_types([ScopeType::new("team", "Team")])
            .permissions([Permission::new("edit", Rule::scoped("coach", "team"))]);
        assert_eq!(validate(&[module]), Vec::<String>::new());
    }

    #[test]
    fn a_scope_type_id_that_is_not_a_slug_is_refused() {
        for id in ["Team", "my-team", "1st", "", "a b"] {
            let module = hello().scope_types([ScopeType::new(id, "T")]);
            let problems = problems_of(&[module]);
            assert!(problems.contains("scope type id"), "id {id:?}: {problems}");
        }
    }

    #[test]
    fn a_rule_naming_the_role_admin_is_refused() {
        for rule in [Rule::role("admin"), Rule::scoped("admin", "team")] {
            let module = hello()
                .scope_types([ScopeType::new("team", "Team")])
                .permissions([Permission::new("edit", rule)]);
            let problems = problems_of(&[module]);
            assert!(
                problems.contains("hello: action 'edit' names the reserved role 'admin'"),
                "{problems}"
            );
        }
    }

    async fn nothing() {}

    #[test]
    fn a_route_naming_a_declared_permission_is_valid() {
        let module = hello().routes([Route::get("/greeting", "read", nothing)]);
        assert_eq!(validate(&[module]), Vec::<String>::new());
    }

    #[test]
    fn a_route_naming_an_undeclared_permission_is_refused() {
        let module = hello().routes([Route::get("/greeting", "write", nothing)]);
        let problems = problems_of(&[module]);
        assert!(
            problems.contains(
                "hello: route GET /greeting names the permission 'write', which hello does not declare"
            ),
            "{problems}"
        );
    }

    #[test]
    fn two_routes_with_the_same_method_and_path_are_refused() {
        let module = hello().routes([
            Route::get("/greeting", "read", nothing),
            Route::get("/greeting", "read", nothing),
        ]);
        let problems = problems_of(&[module]);
        assert!(
            problems.contains("hello: route GET /greeting is declared twice"),
            "{problems}"
        );
    }

    #[test]
    fn the_same_path_with_two_methods_is_valid() {
        let module = hello().routes([
            Route::get("/greeting", "read", nothing),
            Route::put("/greeting", "read", nothing),
        ]);
        assert_eq!(validate(&[module]), Vec::<String>::new());
    }

    #[test]
    fn a_route_path_that_does_not_start_with_a_slash_is_refused() {
        let module = hello().routes([Route::get("greeting", "read", nothing)]);
        let problems = problems_of(&[module]);
        assert!(
            problems.contains("hello: route GET greeting must have a path starting with '/'"),
            "{problems}"
        );
    }

    fn two_tiles(read: Permission, configure: Permission) -> Module {
        Module::new("games")
            .tile(Tile::new("games").available_with("games.read"))
            .tile(Tile::new("games-admin").available_with("games.configure"))
            .permissions([read, configure])
    }

    #[test]
    fn a_module_with_two_tiles_whose_permissions_each_name_one_is_valid() {
        let module = two_tiles(
            Permission::new("read", Rule::LoggedIn).tile("games"),
            Permission::new("configure", Rule::LoggedIn).tile("games-admin"),
        );
        assert_eq!(validate(&[module]), Vec::<String>::new());
    }

    #[test]
    fn a_permission_naming_a_tile_the_module_does_not_have_is_refused() {
        let module = hello().permissions([Permission::new("edit", Rule::LoggedIn).tile("other")]);
        let problems = problems_of(&[module]);
        assert!(
            problems.contains(
                "hello: action 'edit' belongs to tile 'other', which hello does not have"
            ),
            "{problems}"
        );
    }

    #[test]
    fn a_permission_naming_no_tile_in_a_module_with_several_tiles_is_refused() {
        let module = two_tiles(
            Permission::new("read", Rule::LoggedIn).tile("games"),
            Permission::new("configure", Rule::LoggedIn),
        );
        let problems = problems_of(&[module]);
        assert!(
            problems.contains(
                "games: action 'configure' must name the tile it belongs to, because games has several tiles"
            ),
            "{problems}"
        );
    }

    #[test]
    fn a_tile_available_with_a_permission_of_another_tile_is_refused() {
        let module = two_tiles(
            Permission::new("read", Rule::LoggedIn).tile("games"),
            Permission::new("configure", Rule::LoggedIn).tile("games"),
        );
        let problems = problems_of(&[module]);
        assert!(
            problems.contains(
                "games: tile 'games-admin' is available with 'games.configure', which belongs to tile 'games'"
            ),
            "{problems}"
        );
    }
}
