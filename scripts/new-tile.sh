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
mkdir -p "$tile/backend/src" "$tile/backend/migrations" "$tile/backend/tests" "$tile/frontend/src/texts"
touch "$tile/backend/migrations/.gitkeep"
api="$(realpath --relative-to="$tile/backend" "$SKALI_DIR/backend/crates/module-api")"
testing="$(realpath --relative-to="$tile/backend" "$SKALI_DIR/backend/crates/testing")"
tsconfig="$(realpath --relative-to="$tile/frontend" "$SKALI_LINT_DIR/base.tsconfig.json")"

cat > "$tile/README.md" << MD
# Tile: $id

What the tile is for, in one or two sentences.

## Tile

- Id: \`$id\`
- Title:
- Icon: (optional)
- Who gets it by default: admins only, until an admin grants it; it may be granted to the
  public (its rule is public)

## Setup tile and data tile

A module that offers data keeps its setup apart from the data, in two tiles (ADR 0012). The
model is skali's \`hello\` tile.

- The setup tile, \`$id-admin\`, is where the module is configured. It is for admins and
  stays without grants.
- The data tile, \`$id\`, shows the data. Its read permission, \`$id.read\`, has the rule
  public when the data may be public. An admin may grant the data tile to the public.

Nothing is public until an admin grants it.

## Actions and permissions

| Action | Allows | Rule |
|---|---|---|
| \`$id.read\` | see the tile | public |

## Data

None.

## API

Under \`/api/modules/$id\`. Refusals are 401, 403 or 404 with \`{"reason": "..."}\`.

| Route | Permission | Answers |
|---|---|---|
| \`GET /about\` | \`$id.read\` | \`200 {"tile": "$id"}\` |

## Jobs

None.

## Settings

None.

## Pages

In \`frontend/\` (ADR 0014). Their texts are in \`frontend/src/texts/\` (ADR 0032).

| Route | Tile | Page |
|---|---|---|
| \`/$id\` | \`$id\` | what \`GET /about\` answers |

## MCP

None.

A tool names one of the module's permissions. An anonymous MCP caller can call it only when
that permission's tile is granted to the public (ADR 0020).
MD

cat > "$tile/backend/Cargo.toml" << TOML
[package]
name = "tile-$id"
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
skali-module-api = { path = "$api" }

[dev-dependencies]
skali-testing = { path = "$testing" }
TOML

cat > "$tile/backend/build.rs" << 'RUST'
//! Has cargo rebuild the tile when a migration is added, renamed or removed.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
RUST

cat > "$tile/backend/src/lib.rs" << RUST
//! The \`$id\` tile. See the tile spec in \`../../README.md\`.

use skali_module_api::{Module, Permission, Route, Rule, Tile};

mod api;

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
        .routes([Route::get("/about", "read", api::about)])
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

cat > "$tile/backend/src/api.rs" << RUST
//! The routes of the \`$id\` tile, served under \`/api/modules/$id\`.

use skali_module_api::axum::Json;
use skali_module_api::serde_json::{json, Value};
use skali_module_api::Ctx;

/// \`GET /about\`: a first route to build on. \`ctx\` gives who is acting
/// (\`ctx.actor()\`), a further permission check (\`ctx.authorize(..)\`) and
/// the database (\`ctx.db()\`), where this tile's tables are \`$id.<table>\`.
pub async fn about(_ctx: Ctx) -> Json<Value> {
    Json(json!({ "tile": "$id" }))
}
RUST

cat > "$tile/backend/tests/routes.rs" << RUST
//! The routes of the \`$id\` tile, called through skali's real router.

use skali_testing::{json, run, TestApp};

#[test]
fn whoever_has_the_tile_reads_about() {
    run(async {
        let app = TestApp::new(tile_$id::module()).await;
        let user = app.user("bob@club.example").await;
        app.grant_to_logged_in("$id").await;
        let answer = app.get(&user, "/about").await;
        assert_eq!((answer.status, answer.body), (200, json!({ "tile": "$id" })));
    });
}

#[test]
fn a_user_without_the_tile_is_refused() {
    run(async {
        let app = TestApp::new(tile_$id::module()).await;
        let user = app.user("bob@club.example").await;
        assert_eq!(app.get(&user, "/about").await.status, 403);
    });
}
RUST

# React and its types as the kit has them, so that the versions are named once
jq --arg name "@skali/tile-$id" '{
    name: $name,
    private: true,
    type: "module",
    dependencies: {"@skali/client": "workspace:*", "@skali/kit": "workspace:*"},
    peerDependencies: .peerDependencies,
    devDependencies: (.devDependencies | {"@types/react", react})
}' "$SKALI_DIR/frontend/kit/package.json" > "$tile/frontend/package.json"

cat > "$tile/frontend/tsconfig.json" << JSON
{
  "extends": "$tsconfig",
  "include": ["src"]
}
JSON

cat > "$tile/frontend/src/index.ts" << TS
import type { TilePages } from "@skali/kit";
import { AboutPage } from "./AboutPage";

export const pages: TilePages = {
  "/$id": AboutPage,
};
TS

texts="$tile/frontend/src/texts"
cat > "$texts/en.ts" << TS
export const en = {
  title: "$id",
  loadFailed: "The page could not be loaded.",
  aboutTile: (tile: string) => \`This is the \${tile} tile.\`,
};
TS

# skali's tiles have every language; a variant's own start with one
if [[ "$REPO_DIR" == "$SKALI_DIR" ]]; then
    cat > "$texts/sv.ts" << TS
import type { en } from "./en";

export const sv: typeof en = {
  title: "$id",
  loadFailed: "Sidan kunde inte läsas in.",
  aboutTile: (tile) => \`Det här är tilen \${tile}.\`,
};
TS
    cat > "$texts/index.ts" << TS
import { texts } from "@skali/kit";
import { en } from "./en";
import { sv } from "./sv";

export const ${id}Texts = texts({ en, sv });
TS
else
    cat > "$texts/index.ts" << TS
import { oneLanguageTexts } from "@skali/kit";
import { en } from "./en";

// One language, shown whatever the setting is. For a second one, add its file
// and join the two with \`texts\` (skali's frontend/kit/README.md).
export const ${id}Texts = oneLanguageTexts(en);
TS
fi

cat > "$tile/frontend/src/AboutPage.tsx" << TSX
import { Message, PageLayout, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";
import { ${id}Texts } from "./texts";

/** A first page to build on: what \`GET /about\` answers. */
export function AboutPage({ client, moduleId }: TilePageProps) {
  const [about, setAbout] = useState<{ tile: string } | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.readModule<{ tile: string }>(moduleId, "/about").then(setAbout, () => setFailed(true));
  }, [client, moduleId]);

  return (
    <PageLayout title={${id}Texts.title}>
      {failed && <Message>{${id}Texts.loadFailed}</Message>}
      {about && <p>{${id}Texts.aboutTile(about.tile)}</p>}
    </PageLayout>
  );
}
TSX

# The templates' line breaks depend on the length of the id
rustfmt --edition 2021 "$tile/backend/src/lib.rs" "$tile/backend/tests/routes.rs"

# A variant repo gets its workspace with its first tile. The tiles are listed by
# name because Dependabot does not understand `tiles/*/backend`. A list in
# another form, such as that pattern, is left as it is; lint names a tile that
# is missing from it.
workspace="$REPO_DIR/Cargo.toml"
[[ -f "$workspace" ]] || printf '[workspace]\nresolver = "2"\nmembers = [\n]\n' > "$workspace"
sed -i "/^members = \[\$/,/^\]/ s|^\]|    \"tiles/$id/backend\",\n]|" "$workspace"

echo "created tiles/$id/"
echo "next: fill in tiles/$id/README.md, add \"$id\" to the tiles list of a file in variants/,"
echo "      and add the tile to that variant's panel config, panel-<variant>.json"
