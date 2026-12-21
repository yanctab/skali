#!/usr/bin/env bash
# Creates the folder for a new tile in this repo.
#
#   new-tile.sh <id>
source "$(dirname "$0")/lib.sh"

id="${1:-}"
[[ -n "$id" ]] || die "usage: just new-tile <id>"
is_tile_id "$id" || die "tile id '$id' must be lowercase letters and digits, starting with a letter"

while IFS= read -r root; do
    [[ ! -e "$root/$id" ]] || die "tile '$id' already exists: $root/$id"
done < <(tile_roots)

tile="$REPO_DIR/tiles/$id"
mkdir -p "$tile/backend/src" "$tile/backend/migrations"
touch "$tile/backend/migrations/.gitkeep"
api="$(realpath --relative-to="$tile/backend" "$SKALI_DIR/backend/crates/module-api")"

cat > "$tile/README.md" << MD
# Tile: $id

What the tile is for, in one or two sentences.

## Tile

- Id: \`$id\`
- Title:
- Icon:
- Who gets it by default: public

## Actions and permissions

| Action | Allows | Rule |
|---|---|---|
| \`$id.read\` | see the tile | public |

## Data

None.

## API

None.

## Jobs

None.

## Settings

None.

## Pages

None.

## MCP

None.
MD

cat > "$tile/backend/Cargo.toml" << TOML
[package]
name = "tile-$id"
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
skali-module-api = { path = "$api" }
TOML

cat > "$tile/backend/src/lib.rs" << RUST
//! The \`$id\` tile. See the tile spec in \`../../README.md\`.

use skali_module_api::{Module, Permission, Rule, Tile};

pub fn module() -> Module {
    Module::new("$id")
        .version(env!("CARGO_PKG_VERSION"))
        .tile(
            Tile::new("$id")
                .title("$id")
                .available_with("$id.read")
                .route("/$id"),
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
            let name = tile.available_with.as_deref().expect("every tile names a permission");
            assert!(module.rule_for(name).is_some(), "{name} is not declared");
        }
    }
}
RUST

# The template's line breaks depend on the length of the id
rustfmt --edition 2021 "$tile/backend/src/lib.rs"

# A variant repo gets its workspace with its first tile
if [[ ! -f "$REPO_DIR/Cargo.toml" ]]; then
    printf '[workspace]\nresolver = "2"\nmembers = ["tiles/*/backend"]\n' > "$REPO_DIR/Cargo.toml"
fi

echo "created tiles/$id/"
echo "next: fill in tiles/$id/README.md, and add \"$id\" to the tiles list of a file in variants/"
