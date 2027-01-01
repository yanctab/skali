#!/usr/bin/env bash
# Tests which page tests `just test <tile>` runs, the way a variant repo uses
# the recipe, in a temporary repo outside this one, and what `just test --smoke`
# runs, in a stand-in for skali's own repo. pnpm is a stand-in (a system
# boundary) that records what it was asked to run. Also which tile texts
# `just test` finds missing in skali, from a `describe --json` written here.
# Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR
failed=0

check() { # check <name> <command...>
    local name="$1"
    shift
    if "$@" > "$tmp/output" 2>&1; then
        echo "ok   selftest: $name"
    else
        echo "FAIL selftest: $name"
        sed 's/^/     /' "$tmp/output"
        failed=$((failed + 1))
    fi
}

# A repo with tiles and page tests of its own. It has no Cargo.toml, so the
# Rust side runs nothing and needs no database behind its URL.
repo="$tmp/repo"
mkdir -p "$tmp/bin" "$repo/frontend/ui/src/sub"
printf "import '%s/skali.just'\n" "$skali" > "$repo/justfile"
for id in news newsletter quiet; do
    mkdir -p "$repo/tiles/$id/frontend"
    echo '{}' > "$repo/tiles/$id/frontend/package.json"
done
echo 'import { List } from "../../../tiles/news/frontend/src/List";' > "$repo/frontend/ui/src/list.test.ts"
printf 'import {\n  Page,\n} from "../../../../tiles/news/frontend/src";\n' > "$repo/frontend/ui/src/sub/page.test.tsx"
echo 'import { Send } from "../../../tiles/newsletter/frontend/src/Send";' > "$repo/frontend/ui/src/send.test.ts"
echo 'const all = import.meta.glob("../../../tiles/*/frontend/src/**/*.tsx");' > "$repo/frontend/ui/src/all.test.ts"

# Fails the vitest run when FAILING_TEST is among the files
cat > "$tmp/bin/pnpm" << 'PNPM'
#!/usr/bin/env bash
echo "$*" >> "$PNPM_LOG"
[[ -z "${FAILING_TEST:-}" || " $* " != *" $FAILING_TEST "* ]]
PNPM
chmod +x "$tmp/bin/pnpm"

# recipe <args...>: `just test <args>` in the repo; $tmp/pnpm.log says what ran
recipe() {
    : > "$tmp/pnpm.log"
    env -C "$repo" PATH="$tmp/bin:$PATH" PNPM_LOG="$tmp/pnpm.log" \
        SKALI_DATABASE_URL=postgres://nobody@localhost:1/none just test "$@"
}

# The files each vitest run was given, one line per run
vitest_runs() {
    sed -n 's/.* exec vitest run //p' "$tmp/pnpm.log"
}

runs_the_tiles_page_tests() { # runs_the_tiles_page_tests <just test args...>
    recipe "$@" || return 1
    [[ "$(vitest_runs)" == "src/list.test.ts src/sub/page.test.tsx" ]] || { cat "$tmp/pnpm.log"; return 1; }
}
check "just test <tile> --frontend runs the page tests that import the tile, and no others" \
    runs_the_tiles_page_tests news --frontend
check "just test <tile> runs the same page tests" runs_the_tiles_page_tests news

a_failing_page_test_fails_the_recipe() {
    ! FAILING_TEST=src/list.test.ts recipe news --frontend
}
check "just test <tile> fails when one of its page tests fails" a_failing_page_test_fails_the_recipe

# A tile that no page test imports
says_it_found_no_page_tests() { # says_it_found_no_page_tests <just test args...>
    recipe "$@" > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ "$(tail -n 1 "$tmp/said")" == *"No page tests were found for quiet"* ]] &&
        ! grep -qi 'tests passed\.' <(tail -n 1 "$tmp/said") || { cat "$tmp/said"; return 1; }
    [[ -z "$(vitest_runs)" ]] || { cat "$tmp/pnpm.log"; return 1; }
}
check "just test <tile> --frontend says that a tile has no page tests" says_it_found_no_page_tests quiet --frontend
check "just test <tile> says that a tile has no page tests" says_it_found_no_page_tests quiet

# Kept from before: a tile's own test script runs, and --rust runs no pages
runs_the_tiles_own_script() {
    echo '{"scripts": {"test": "true"}}' > "$repo/tiles/quiet/frontend/package.json"
    recipe quiet --frontend > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    grep -qx -- "--dir $repo/tiles/quiet/frontend run --if-present test" "$tmp/pnpm.log" &&
        ! grep -q 'No page tests' "$tmp/said" || { cat "$tmp/said" "$tmp/pnpm.log"; return 1; }
}
check "just test <tile> runs the tile's own test script" runs_the_tiles_own_script
rust_side_only() {
    recipe news --rust > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ ! -s "$tmp/pnpm.log" ]] && ! grep -q 'page tests' "$tmp/said" || { cat "$tmp/said" "$tmp/pnpm.log"; return 1; }
}
check "just test <tile> --rust runs no page tests" rust_side_only

# skali's own repo, as far as --smoke goes: the real recipe and script, and a
# stand-in for the smoke test itself, which needs a database and a browser
own="$tmp/own"
mkdir -p "$own/scripts"
cp "$skali/skali.just" "$own/"
cp "$skali/scripts/lib.sh" "$skali/scripts/test.sh" "$own/scripts/"
echo "import 'skali.just'" > "$own/justfile"
cat > "$own/scripts/smoke.sh" << 'SMOKE'
#!/usr/bin/env bash
echo smoke >> "$SMOKE_LOG"
[[ -z "${FAILING_SMOKE:-}" ]]
SMOKE
printf '#!/usr/bin/env bash\necho "cargo $*" >> "$PNPM_LOG"\n' > "$tmp/bin/cargo"
chmod +x "$own/scripts/smoke.sh" "$tmp/bin/cargo"

# own_recipe <args...>: `just test <args>` in it
own_recipe() {
    : > "$tmp/pnpm.log"
    : > "$tmp/smoke.log"
    env -C "$own" PATH="$tmp/bin:$PATH" PNPM_LOG="$tmp/pnpm.log" SMOKE_LOG="$tmp/smoke.log" just test "$@"
}

runs_only_the_smoke_test() {
    own_recipe --smoke || return 1
    [[ "$(cat "$tmp/smoke.log")" == smoke && ! -s "$tmp/pnpm.log" ]] || { cat "$tmp/smoke.log" "$tmp/pnpm.log"; return 1; }
}
check "just test --smoke runs the smoke test and nothing else" runs_only_the_smoke_test
a_failing_smoke_test_fails_the_recipe() {
    ! FAILING_SMOKE=1 own_recipe --smoke && [[ "$(cat "$tmp/smoke.log")" == smoke ]]
}
check "just test --smoke fails when the smoke test fails" a_failing_smoke_test_fails_the_recipe

refuses_and_says() { # refuses_and_says <message> <command...>
    local message="$1"
    shift
    ! "$@" > "$tmp/said" 2>&1 && grep -q -- "$message" "$tmp/said" && [[ ! -s "$tmp/smoke.log" ]] ||
        { cat "$tmp/said"; return 1; }
}
for other in --rust --frontend --no-variants hello; do
    check "just test --smoke $other is refused" refuses_and_says "--smoke goes alone" own_recipe --smoke "$other"
done
: > "$tmp/smoke.log"
check "just test --smoke in a variant repo says that it has no smoke test" \
    refuses_and_says "only skali itself has a smoke test" recipe --smoke

# The check of skali's tile titles and descriptions, on what `describe --json`
# says. It takes the languages from there, so a new one is checked unchanged.
tile_texts() { # tile_texts <languages> <tiles of one module>, both JSON
    jq -n --argjson languages "$1" --argjson tiles "$2" '{languages: $languages, modules: [{tiles: $tiles}]}' |
        "$skali/scripts/tile-texts.sh"
}
whole='{"id": "news", "title": "News", "description": "d", "titles": {"sv": "Nytt"}, "descriptions": {"sv": "b"}}'
passes_whole_tiles() {
    tile_texts '["en", "sv"]' "[$whole]"
}
check "tile texts: a tile with a title and a description in every language passes" passes_whole_tiles
names_what_is_missing() { # names_what_is_missing <languages> <tiles> <expected lines>
    ! tile_texts "$1" "$2" > "$tmp/said" 2>&1 && [[ "$(grep '^tile ' "$tmp/said")" == "$3" ]] ||
        { cat "$tmp/said"; return 1; }
}
check "tile texts: a missing translation fails, naming the tile, field and language" \
    names_what_is_missing '["en", "sv"]' "[$whole, $(jq -c '.id = "polls" | del(.descriptions)' <<< "$whole")]" \
    "tile polls: no description in sv"
check "tile texts: an empty plain text counts as missing in English" \
    names_what_is_missing '["en", "sv"]' "[$(jq -c '.title = ""' <<< "$whole")]" "tile news: no title in en"
check "tile texts: a title or description of only white space counts as missing" \
    names_what_is_missing '["en", "sv"]' "[$(jq -c '.title = " \t\n" | .descriptions.sv = "   "' <<< "$whole")]" \
    $'tile news: no title in en\ntile news: no description in sv'
check "tile texts: a language that is new to skali is asked of every tile" \
    names_what_is_missing '["en", "sv", "de"]' "[$whole]" \
    $'tile news: no title in de\ntile news: no description in de'

# In a variant repo the frontend step runs the test scripts of the repo's own
# packages only, never those of skali's, which the workspace also lists
runs_the_own_packages_only() { # runs_the_own_packages_only <just test args...>
    local filters="" id
    for id in news newsletter quiet; do
        filters+=" --filter ./tiles/$id/frontend"
    done
    recipe "$@" > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ "$(grep ' run --if-present test$' "$tmp/pnpm.log")" == "--dir $repo --recursive$filters run --if-present test" ]] ||
        { cat "$tmp/pnpm.log"; return 1; }
}
check "just test --frontend in a variant repo runs the test scripts of its own packages only" \
    runs_the_own_packages_only --frontend
check "just test in a variant repo runs the test scripts of its own packages only" runs_the_own_packages_only

# A variant repo with no frontend packages of its own: a folder without a
# package.json is not one
bare="$tmp/bare"
mkdir -p "$bare/tiles/news/frontend"
cp "$repo/justfile" "$bare/"
passes_without_own_packages() {
    repo="$bare" recipe --frontend > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ ! -s "$tmp/pnpm.log" ]] || { cat "$tmp/said" "$tmp/pnpm.log"; return 1; }
}
check "just test --frontend passes a variant repo with no frontend packages, running none" passes_without_own_packages

if [[ $failed -ne 0 ]]; then
    echo "$failed selftest check(s) failed."
    exit 1
fi
