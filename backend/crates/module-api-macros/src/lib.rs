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
    let dir = Path::new(&manifest).join(folder);
    let entries = std::fs::read_dir(&dir)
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
