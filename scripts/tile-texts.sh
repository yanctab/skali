#!/usr/bin/env bash
# Fails when a tile lacks a title or a description in a language skali knows,
# and names each tile, field and language. Reads `skali describe --json` on
# stdin, which lists both the languages and the tiles. The plain title and
# description are the English ones. `just test` asks this of skali's own tiles
# only: a variant's tile may have one language.
# A text of only white space counts as missing.
set -euo pipefail

missing="$(jq -r '.languages[] as $language
    | .modules[].tiles[] as $tile
    | ("title", "description") as $field
    | select((($tile[$field + "s"][$language]) // (if $language == "en" then $tile[$field] else null end) // "") | test("^\\s*$"))
    | "tile \($tile.id): no \($field) in \($language)"')"
if [[ -n "$missing" ]]; then
    printf '%s\n' "$missing" >&2
    echo "error: every tile of skali has a title and a description in every language" >&2
    exit 1
fi
