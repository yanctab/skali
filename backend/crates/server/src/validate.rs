//! Checks the set of tiles a build was given. Run at every start, so a
//! mistake in a tile stops the program with a clear message.

use std::collections::HashSet;

use skali_module_api::Module;

/// Returns every problem found; an empty list means the set is valid.
pub fn validate(modules: &[Module]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut module_ids = HashSet::new();
    let mut tile_ids = HashSet::new();

    for module in modules {
        if !is_module_id(&module.id) {
            problems.push(format!(
                "module id '{}' must be lowercase letters and digits, starting with a letter",
                module.id
            ));
        }
        if !module_ids.insert(module.id.as_str()) {
            problems.push(format!(
                "module id '{}' is used by more than one tile crate",
                module.id
            ));
        }

        let mut actions = HashSet::new();
        for permission in &module.permissions {
            if !is_action(&permission.action) {
                problems.push(format!(
                    "{}: action '{}' must be dot-separated lowercase words, for example 'match.read'",
                    module.id, permission.action
                ));
            }
            if !actions.insert(permission.action.as_str()) {
                problems.push(format!(
                    "{}: action '{}' is declared twice",
                    module.id, permission.action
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
                Some(_) => {}
            }
        }
    }

    problems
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
    use skali_module_api::{Permission, Rule, Tile};

    fn hello() -> Module {
        Module::new("hello")
            .tile(Tile::new("hello").available_with("hello.read"))
            .permissions([Permission::new("read", Rule::Public)])
    }

    fn problems_of(modules: &[Module]) -> String {
        validate(modules).join("\n")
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
}
