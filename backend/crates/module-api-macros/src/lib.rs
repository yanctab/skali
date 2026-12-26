//! Compile-time helpers, re-exported by `skali-module-api`. A tile never
//! depends on this crate directly.

use proc_macro::TokenStream;
use std::path::Path;

/// `embed_migrations!("migrations")`: embeds the SQL files of a folder,
/// relative to the tile crate's own folder, as a `Vec<Migration>`.
///
/// The file-name convention is documented in `skali-module-api`. A file
/// that does not follow it stops the build with a message naming the file.
/// Hidden files (a `.gitkeep` that keeps an empty folder in git) are ignored.
///
/// The crate needs a `build.rs` that has cargo watch the folder; without it
/// the build stops with a message that gives the file.
#[proc_macro]
pub fn embed_migrations(input: TokenStream) -> TokenStream {
    match expand(&input.to_string()) {
        Ok(code) => code.parse().expect("generated code is valid"),
        Err(message) => format!("compile_error!({message:?})")
            .parse()
            .expect("compile_error is valid"),
    }
}

fn expand(input: &str) -> Result<String, String> {
    let folder = input
        .trim()
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or("embed_migrations! takes the folder name as a string literal")?;
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| "embed_migrations! must run under cargo".to_string())?;
    watched(Path::new(&manifest), folder)?;
    expand_dir(&Path::new(&manifest).join(folder))
}

/// Cargo only knows the files that `include_str!` read at the last build, and a
/// proc macro on stable Rust cannot name a folder to watch. So the tile's
/// `build.rs` has to, or a new migration would not rebuild the tile.
fn watched(manifest: &Path, folder: &str) -> Result<(), String> {
    let line = format!("cargo:rerun-if-changed={folder}");
    let script = manifest.join("build.rs");
    if std::fs::read_to_string(&script).is_ok_and(|text| text.contains(&line)) {
        return Ok(());
    }
    Err(format!(
        "embed_migrations! needs cargo to watch the folder, so that a new migration \
         rebuilds the tile. Put this in {}:\n\n\
         fn main() {{\n    println!(\"{line}\");\n}}\n",
        script.display()
    ))
}

/// The code for the migrations in `dir`: a `vec!` of `Migration`s in
/// version order.
fn expand_dir(dir: &Path) -> Result<String, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("cannot read the migrations folder {}: {e}", dir.display()))?;

    let mut found = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("migration file {} has no usable name", path.display()))?
            .to_string();
        if name.starts_with('.') {
            continue;
        }
        let (version, description) = parse_name(&name)?;
        found.push((version, description, path));
    }
    found.sort_by_key(|(version, _, _)| *version);

    let mut code = String::from("vec![");
    for (version, description, path) in found {
        code.push_str(&format!(
            "::skali_module_api::Migration::new({version}u32, {description:?}, include_str!({:?})),",
            path.display().to_string()
        ));
    }
    code.push(']');
    Ok(code)
}

/// `NNNN_some_description.sql` gives version `NNNN` and description
/// `some description`.
fn parse_name(name: &str) -> Result<(u32, String), String> {
    let misnamed = || {
        format!(
            "migration file '{name}' is misnamed: expected <version>_<description>.sql, \
             for example 0001_create_greeting.sql (version a positive integer, \
             description lowercase letters, digits and underscores)"
        )
    };
    let stem = name.strip_suffix(".sql").ok_or_else(misnamed)?;
    let (version, description) = stem.split_once('_').ok_or_else(misnamed)?;
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) {
        return Err(misnamed());
    }
    let version: u32 = version.parse().map_err(|_| misnamed())?;
    if version == 0
        || description.is_empty()
        || !description
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(misnamed());
    }
    Ok((version, description.replace('_', " ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty folder under the system's temp folder.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "skali-embed-migrations-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn hidden_files_in_the_migrations_folder_are_ignored() {
        let dir = scratch("hidden");
        std::fs::write(dir.join(".gitkeep"), "").unwrap();
        std::fs::write(dir.join(".DS_Store"), "not sql").unwrap();
        std::fs::write(dir.join("0001_create_team.sql"), "CREATE TABLE team ();").unwrap();

        let code = expand_dir(&dir).unwrap();

        assert_eq!(code.matches("Migration::new(").count(), 1, "{code}");
        assert!(code.contains(r#"1u32, "create team""#), "{code}");
        assert!(
            !code.contains(".gitkeep") && !code.contains(".DS_Store"),
            "{code}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_tile_whose_build_rs_does_not_watch_the_folder_is_refused() {
        let dir = scratch("untracked");

        assert!(watched(&dir, "migrations").is_err());
        std::fs::write(dir.join("build.rs"), "fn main() {}").unwrap();
        let message = watched(&dir, "migrations").unwrap_err();
        assert!(
            message.contains("cargo:rerun-if-changed=migrations"),
            "{message}"
        );
        std::fs::write(
            dir.join("build.rs"),
            "fn main() { println!(\"cargo:rerun-if-changed=migrations\"); }",
        )
        .unwrap();
        assert_eq!(watched(&dir, "migrations"), Ok(()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_with_only_a_gitkeep_embeds_no_migrations() {
        let dir = scratch("empty");
        std::fs::write(dir.join(".gitkeep"), "").unwrap();

        assert_eq!(expand_dir(&dir).unwrap(), "vec![]");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
