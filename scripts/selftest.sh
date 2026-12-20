#!/usr/bin/env bash
# Tests skali's recipes the way a variant repo uses them: a scratch repo
# with a copy of skali in skali/, a justfile that imports skali.just, a
# variant and a tile of its own.
#
# The scratch repo is kept under target/selftest so repeated runs are
# incremental.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
repo="$skali/target/selftest/variant"
failed=0

check() { # check <name> <command...>
    local name="$1"
    shift
    if "$@" > "$repo/.last-output" 2>&1; then
        echo "ok   selftest: $name"
    else
        echo "FAIL selftest: $name"
        sed 's/^/     /' "$repo/.last-output"
        failed=$((failed + 1))
    fi
}

# refuses <name> <expected message> <command...>: the command must fail and say why
refuses() {
    local name="$1" message="$2"
    shift 2
    if "$@" > "$repo/.last-output" 2>&1; then
        echo "FAIL selftest: $name (the command succeeded)"
        failed=$((failed + 1))
    elif grep -q -- "$message" "$repo/.last-output"; then
        echo "ok   selftest: $name"
    else
        echo "FAIL selftest: $name (no message containing '$message')"
        sed 's/^/     /' "$repo/.last-output"
        failed=$((failed + 1))
    fi
}

# A fresh copy of skali's files (tracked and new, never build output),
# keeping the scratch repo's own target/ for speed
mkdir -p "$repo"
rm -rf "$repo/skali" "$repo/tiles" "$repo/variants" "$repo/Cargo.toml" "$repo/.skali"
mkdir -p "$repo/skali" "$repo/variants"
(cd "$skali" && git ls-files -co --exclude-standard -z | xargs -0 cp --parents -t "$repo/skali")
printf "import 'skali/skali.just'\n" > "$repo/justfile"
cd "$repo"

unset SKALI_DIR REPO_DIR

recipes="$(just --summary)"
has_fixed_recipes() {
    local r
    for r in setup dev build lint test package docs release new-tile; do
        tr ' ' '\n' <<< "$recipes" | grep -qx "$r" || { echo "missing recipe: $r"; return 1; }
    done
}
check "a variant repo gets the fixed recipe names by importing skali.just" has_fixed_recipes

check "new-tile creates a customer tile" just new-tile clubnews
check "the new tile is in the variant repo, not in skali" test -f tiles/clubnews/backend/src/lib.rs -a ! -e skali/tiles/clubnews

printf 'tiles = [\n  "hello",\n  "clubnews",\n]\n' > variants/club.toml

check "a freshly created tile passes lint" just lint
check "the variant builds with a generic tile and its own tile, and tests pass" just test

described() {
    [[ "$(just describe club --json | jq -c '[.variant, (.modules | map(.id) | sort)]')" == '["club",["clubnews","hello"]]' ]]
}
check "the program reports its variant and exactly its tiles" described

refuses "new-tile refuses an id that a generic tile has" "already exists" just new-tile hello
refuses "new-tile refuses an id that is not a slug" "must be lowercase letters and digits" just new-tile Club-News

mkdir -p tiles/hello
refuses "a tile id in both the variant repo and skali stops the build" "exists in more than one place" just build club
rmdir tiles/hello

printf 'tiles = ["nosuch"]\n' > variants/broken.toml
refuses "a variant that lists an unknown tile stops the build" "tile 'nosuch' not found" just build broken
rm variants/broken.toml

refuses "an unknown variant is refused" "no such variant" just build nosuch

if [[ $failed -ne 0 ]]; then
    echo "$failed selftest check(s) failed."
    exit 1
fi
