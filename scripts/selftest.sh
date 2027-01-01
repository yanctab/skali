#!/usr/bin/env bash
# Tests skali's recipes the way a variant repo uses them: a scratch repo
# with a copy of skali in skali/, a justfile that imports skali.just, a
# variant and a tile of its own.
#
# The scratch repo is kept under target/selftest so repeated runs are
# incremental.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
if [[ "${REPO_DIR:-$skali}" != "$skali" ]]; then
    echo "selftest: only in the skali repo, nothing to do here"
    exit 0
fi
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
# keeping the scratch repo's own target/ (programs and frontends). The files
# keep their times, so that cargo rebuilds only what has changed since the
# last run.
mkdir -p "$repo"
rm -rf "$repo/skali" "$repo/tiles" "$repo/variants" "$repo/Cargo.toml" "$repo/.skali" "$repo/pnpm-lock.yaml" \
    "$repo"/panel-*.json "$repo/rust-toolchain.toml" "$repo/work \"here\"" "$repo/elsewhere" \
    "$repo/deploy" "$repo/.github" "$repo/.git" "$repo/.gitignore" "$repo/eslint-suppressions.json" \
    "$repo/frontend"
mkdir -p "$repo/skali" "$repo/variants"
(cd "$skali" && git ls-files -co --exclude-standard -z | xargs -0 cp --parents --preserve=timestamps -t "$repo/skali")
printf "import 'skali/skali.just'\n" > "$repo/justfile"
cd "$repo"

unset SKALI_DIR REPO_DIR INVOCATION_DIR

# The scratch repo builds into this checkout's target tree, so that the
# dependencies are compiled once
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$skali/target}"

recipes="$(just --summary)"
has_fixed_recipes() {
    local r
    for r in setup dev build lint test selftest ci package docs release new-tile db-up db-down fmt admin-create admin mail seed run tick tiles panel-init clean clean-worktrees up down ready secrets-key secrets-edit secrets-apply secrets-check secrets-rekey backup-storage-up backup-storage-down backup-storage-delete cluster-up cluster-down cluster-trust cluster-run status logs argocd-up try deploy db-restore db-remove db-backups-remove; do
        tr ' ' '\n' <<< "$recipes" | grep -qx "$r" || { echo "missing recipe: $r"; return 1; }
    done
}
check "a variant repo gets the fixed recipe names by importing skali.just" has_fixed_recipes

# Dependabot reads skali's workspace from the two committed files
committed_workspace_is_the_generated_one() {
    local copy="$repo/skali"
    [[ -f "$copy/package.json" ]] || { echo "skali has no package.json at its root"; return 1; }
    mv "$copy/pnpm-workspace.yaml" .committed-workspace || return 1
    REPO_DIR="$copy" SKALI_DIR="$copy" "$copy/scripts/workspace.sh" || return 1
    diff .committed-workspace "$copy/pnpm-workspace.yaml"
}
check "skali commits the workspace file that the recipes generate" committed_workspace_is_the_generated_one

check "new-tile creates a customer tile" just new-tile clubnews
cp .last-output .new-tile-output
new_tile_names_both_files() {
    tail -n 2 .new-tile-output | tr '\n' ' ' | grep -q 'variants/.*panel config, panel-<variant>.json'
}
check "new-tile ends by naming the variant file and the panel config" new_tile_names_both_files
new_tile_has_one_language() {
    local texts=tiles/clubnews/frontend/src/texts
    [[ -f "$texts/en.ts" && ! -e "$texts/sv.ts" ]] && grep -q 'oneLanguageTexts(en)' "$texts/index.ts"
}
check "a new tile of a variant repo has its texts in one language" new_tile_has_one_language
# In skali itself, which the copy is for this one command
in_skali() { # in_skali <script> [args...]
    local script="$1"
    shift
    REPO_DIR="$repo/skali" SKALI_DIR="$repo/skali" "skali/scripts/$script" "$@"
}
new_tile_of_skali_has_both_languages() {
    local texts=skali/tiles/clubpoll/frontend/src/texts status=0
    cp skali/Cargo.toml .skali-workspace
    in_skali new-tile.sh clubpoll &&
        [[ -f "$texts/en.ts" && -f "$texts/sv.ts" ]] && grep -qF 'texts({ en, sv })' "$texts/index.ts" || status=1
    mv .skali-workspace skali/Cargo.toml
    rm -rf skali/tiles/clubpoll
    return "$status"
}
check "a new tile of skali has its texts in English and Swedish" new_tile_of_skali_has_both_languages
mkdir -p skali/tiles/halfdone/frontend/src/texts
touch skali/tiles/halfdone/frontend/src/texts/en.ts
refuses "just test in skali fails on a tile whose texts lack a language" \
    "tiles/halfdone/frontend/src/texts/sv.ts is missing" in_skali test.sh
rm -r skali/tiles/halfdone
new_tile_joins_the_workspace() {
    local copy status=0
    printf '[workspace]\nresolver = "2"\nmembers = [\n    "tiles/clubnews/backend",\n]\n' | diff - Cargo.toml || return 1
    copy="$(mktemp -d)"
    printf "import '%s/skali/skali.just'\n" "$PWD" > "$copy/justfile"
    printf '[workspace]\nmembers = [\n    "tiles/first/backend",\n]\n\n[profile.dev]\ndebug = [\n]\n' > "$copy/Cargo.toml"
    env -C "$copy" just new-tile second &&
        printf '[workspace]\nmembers = [\n    "tiles/first/backend",\n    "tiles/second/backend",\n]\n\n[profile.dev]\ndebug = [\n]\n' |
        diff - "$copy/Cargo.toml" || status=1
    printf '[workspace]\nmembers = ["tiles/*/backend"]\n' > "$copy/Cargo.toml"
    env -C "$copy" just new-tile third &&
        printf '[workspace]\nmembers = ["tiles/*/backend"]\n' | diff - "$copy/Cargo.toml" || status=1
    rm -rf "$copy"
    return "$status"
}
check "new-tile lists the tile by name in Cargo.toml, and leaves a pattern as it is" new_tile_joins_the_workspace
check "the new tile is in the variant repo, not in skali" test -f tiles/clubnews/backend/src/lib.rs -a ! -e skali/tiles/clubnews
check "the new tile has an empty migrations folder that git keeps" test -d tiles/clubnews/backend/migrations -a -f tiles/clubnews/backend/migrations/.gitkeep
new_tile_tracks_its_migrations() {
    grep -qF 'cargo:rerun-if-changed=migrations' tiles/clubnews/backend/build.rs
}
check "the new tile's build.rs has cargo watch its migrations folder" new_tile_tracks_its_migrations
new_tile_embeds_its_migrations() {
    grep -q 'skali_module_api::embed_migrations!("migrations")' tiles/clubnews/backend/src/lib.rs || return 1
    [[ "$(sed -n '/^\[dependencies\]/,/^$/p' tiles/clubnews/backend/Cargo.toml | grep -c '=')" == 1 ]] || return 1
    sed -n '/^\[dependencies\]/,/^$/p' tiles/clubnews/backend/Cargo.toml | grep -q '^skali-module-api = '
}
check "the new tile embeds its migrations folder and depends on module-api only" new_tile_embeds_its_migrations
check "the new tile spec has a Data section" grep -q '^## Data$' tiles/clubnews/README.md
new_tile_has_a_route_and_a_test() {
    grep -q 'Route::get("/about", "read", api::about)' tiles/clubnews/backend/src/lib.rs || return 1
    grep -q 'TestApp::new(tile_clubnews::module())' tiles/clubnews/backend/tests/routes.rs || return 1
    [[ "$(sed -n '/^\[dev-dependencies\]/,$p' tiles/clubnews/backend/Cargo.toml | grep -c '=')" == 1 ]] || return 1
    sed -n '/^\[dev-dependencies\]/,$p' tiles/clubnews/backend/Cargo.toml | grep -q '^skali-testing = '
}
check "the new tile has a route with a permission and a test that uses skali-testing only" new_tile_has_a_route_and_a_test
check "the new tile spec lists its route" grep -q 'GET /about' tiles/clubnews/README.md
# A section of the new tile spec on one line, so that a phrase may wrap
new_tile_spec_section() { # new_tile_spec_section <heading>
    sed -n "/^## $1\$/,/^## /p" tiles/clubnews/README.md | tr '\n' ' ' | tr -s ' '
}
new_tile_spec_splits_setup_and_data() {
    local section
    section="$(new_tile_spec_section 'Setup tile and data tile')"
    grep -q 'setup tile.*for admins.*stays without grants' <<< "$section" || return 1
    grep -q 'data tile.*read permission.*public.*admin may grant.*to the public' <<< "$section"
}
check "the new tile spec describes the setup tile and the data tile" new_tile_spec_splits_setup_and_data
new_tile_spec_says_who_calls_a_tool() {
    new_tile_spec_section 'MCP' |
        grep -q "tool names one of the module's permissions.*anonymous.*only when.*tile is granted to the public"
}
check "the new tile spec says when an anonymous caller may call an MCP tool" new_tile_spec_says_who_calls_a_tool
new_tile_route_is_described() {
    local routes
    routes="$(just describe club --json | jq -c '[.modules[] | select(.id == "clubnews") | .routes[] | [.method, .path, .permission]]')"
    [[ "$routes" == '[["GET","/api/modules/clubnews/about","clubnews.read"]]' ]] || { echo "routes: $routes"; return 1; }
}
printf '{"tiles": [\n  "hello",\n  "clubnews"\n]}\n' > variants/club.json
panel_config() { # panel_config <file> <panel name> [tile id...]
    local file="$1" name="$2"
    shift 2
    jq -n --arg name "$name" '{name: $name, tiles: [$ARGS.positional[] | {id: .}]}' --args "$@" > "$file"
}
panel_config panel-club.json "Example Club" hello clubnews

a_new_tile_passes_lint_without_workflows() {
    [[ ! -e .github ]] && just lint
}
check "a freshly created tile passes lint, in a repo without workflows" a_new_tile_passes_lint_without_workflows

mkdir -p .github/workflows
cat > .github/workflows/ci.yml << 'YAML'
on: push
permissions: {}
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/setup-node@v7
YAML
refuses "a workflow with an unpinned action fails lint, which names the file and the line" \
    "\.github/workflows/ci\.yml:7" just lint
rm -r .github

cp Cargo.toml .workspace
sed -i '/clubnews/d' Cargo.toml
refuses "a tile missing from Cargo.toml's list fails lint, which names it" \
    "tiles/clubnews/backend is not in the members list" just lint
mv .workspace Cargo.toml

# What git leaves of a removed tile is skipped; a tile's new files are not. The
# scratch repo is a repository only here: else it is an ignored folder of skali.
git init --quiet
echo 'node_modules/' > .gitignore
leftover=tiles/gone/frontend/node_modules/left/index.js
mkdir -p "$(dirname "$leftover")"
echo 'export {};' > "$leftover"
fmt_and_lint_skip_a_leftover() {
    just fmt && just lint && test -f "$leftover"
}
check "fmt and lint skip a folder of only ignored files, and leave it there" fmt_and_lint_skip_a_leftover
mkdir tiles/gone/frontend/src
echo 'export const gone = 1;' > tiles/gone/frontend/src/index.ts
refuses "a tile frontend with new files and no package.json fails lint, which names it" \
    "tiles/gone/frontend has no package.json" just lint
rm -rf tiles/gone .git .gitignore

# Lint refuses hard-coded colours in a tile frontend (ADR 0019)
colour_page="tiles/clubnews/frontend/src/colour.ts"
printf 'export const fill = "bg-[#ff0000]";\nexport const text = "text-red-500";\n' > "$colour_page"
refuses "a tile frontend with an arbitrary colour value fails lint" "'#ff0000' is a hard-coded colour" just lint
refuses "a tile frontend with a colour of Tailwind's palette fails lint" "'text-red-500' is a hard-coded colour" just lint
printf 'export const colours = "bg-accent";\n' > "$colour_page"
check "a tile frontend with a theme role colour passes lint" just lint
rm "$colour_page"
# Lint refuses a tile's own look, which belongs in the kit (ADR 0019)
style_page="tiles/clubnews/frontend/src/style.ts"
printf 'export const box = "rounded-lg";\n' > "$style_page"
refuses "a tile frontend with a look of its own fails lint" "'rounded-lg' is a look of the page's own" just lint
printf 'export const box = "flex gap-4 p-6 max-w-md";\n' > "$style_page"
check "a tile frontend with layout classes passes lint" just lint
rm "$style_page"
# Lint refuses writing a date without the kit's helpers; the list of old pages
# covers that too (ADR 0032)
call_page="tiles/clubnews/frontend/src/when.ts"
printf 'export const when = new Date().toLocaleString();\n' > "$call_page"
refuses "writing a date without the kit's helpers fails lint" "'toLocaleString' does not follow" just lint
list_the_old_calls() {
    just lint --list-old-pages &&
        jq -e --arg page "$call_page" '. == {($page): {"skali/locale-calls": {count: 1}}}' \
            eslint-suppressions.json &&
        just lint
}
check "just lint --list-old-pages lists a variant's locale calls too" list_the_old_calls
rm "$call_page" eslint-suppressions.json
# Lint refuses a text written into a page; the pages of before are on a list
# that only gets shorter (ADR 0032)
old_page="tiles/clubnews/frontend/src/old.tsx"
old_texts() { # old_texts <text...>: the page with a paragraph for each
    printf 'export const Old = () => (\n  <>\n'
    printf '    <p>%s</p>\n' "$@"
    printf '  </>\n);\n'
}
listed() { # listed <count>: the list has this many texts of the old page, and no more
    jq -e --arg page "$old_page" --argjson count "$1" \
        '. == {($page): {"skali/page-texts": {count: $count}}}' eslint-suppressions.json ||
        { cat eslint-suppressions.json; return 1; }
}
fmt_makes_no_list() { just fmt && [[ ! -e eslint-suppressions.json ]]; }
old_texts One Two > "$old_page"
refuses "without a list of old pages, a written-in text fails lint" "'One' is a text written into the page" just lint
check "fmt makes no list of old pages where there is none" fmt_makes_no_list
list_the_old_pages() {
    just lint --list-old-pages && listed 2 && just lint
}
check "just lint --list-old-pages lists a variant's pages, after which lint passes" list_the_old_pages
refuses "a list of old pages is not made over an old one" "only gets shorter" just lint --list-old-pages
old_texts One Two Three > "$old_page"
refuses "a new text in a listed page fails lint" "'Three' is a text written into the page" just lint
refuses "lint-file fails on a listed page that got a new text" "'Three' is a text written into the page" \
    just lint-file "$PWD/$old_page"
old_texts Two > "$old_page"
check "lint-file passes on a listed page from which a text was moved" just lint-file "$PWD/$old_page"
refuses "a list longer than what is left fails lint" "run 'just fmt'" just lint
fmt_shortens_the_list() {
    just fmt && listed 1 && just lint
}
check "fmt shortens the list of old pages" fmt_shortens_the_list
rm "$old_page"
fmt_removes_an_empty_list() { just fmt && [[ ! -e eslint-suppressions.json ]] && just lint; }
check "fmt removes a list of old pages that is empty" fmt_removes_an_empty_list
# A smoke test takes `test` from the fixtures, which send the browser's requests
# through Node; lint refuses Playwright's own. The fixtures are skali's real ones.
mkdir -p frontend/smoke
printf '{\n  "name": "club-smoke",\n  "private": true\n}\n' > frontend/smoke/package.json
cp skali/frontend/smoke/fixtures.ts frontend/smoke/fixtures.ts
printf 'import { expect, test } from "@playwright/test";\n\ntest("one", () => expect(1).toBe(1));\n' \
    > frontend/smoke/panel.spec.ts
refuses "a smoke test with Playwright's own test fails lint, which names the fixtures" \
    "from the fixtures" just lint
check "the smoke test's fixtures may import Playwright's test" just lint-file "$PWD/frontend/smoke/fixtures.ts"
rm -r frontend
# Only the test variant, generated from the tiles of the variants, is built in
# full (ADR 0029)
rm -rf target/variant/club/frontend target/variant/skali-test/frontend
check "the variant builds with a generic tile and its own tile, and tests pass, the new tile's own included" just test
cp .last-output .test-output
only_the_test_variant_in_full() {
    grep -q '^ok   variant skali-test: clubnews hello' .test-output || { cat .test-output; return 1; }
    [[ -d target/variant/skali-test/frontend ]] || { echo "the test variant has no frontend"; return 1; }
    [[ ! -e target/variant/club/frontend ]] || { echo "club was built in full"; return 1; }
}
check "just test builds only the test variant in full, which has every tile of the variants" only_the_test_variant_in_full
# Each variant's own tile list and panel config, before anything is built in full
printf '{"tiles": ["hello"]}\n' > variants/second.json
panel_config panel-second.json "Second" clubnews
refuses "just test stops on a variant whose panel config does not fit, and names it" \
    "variant second: .*unknown tile 'clubnews'" just test --rust
rm variants/second.json panel-second.json
# skali's crates are members of the variant repo's workspace (Cargo makes a
# path dependency inside the workspace's folder one); their tests are skali's.
# The stand-in for cargo only records what it is asked to test.
tests_only_the_repos_own_crates() {
    local bin="$repo/.fake-cargo"
    mkdir -p "$bin"
    printf '#!/usr/bin/env bash\necho "$*" > "%s/args"\n' "$bin" > "$bin/cargo"
    chmod +x "$bin/cargo"
    PATH="$bin:$PATH" just test --rust --no-variants > /dev/null || return 1
    grep -q -- '-p tile-clubnews' "$bin/args" && ! grep -q -- '--workspace' "$bin/args" ||
        { echo "cargo $(cat "$bin/args")"; return 1; }
}
check "just test in a variant repo runs the tests of its own crates, not skali's" tests_only_the_repos_own_crates
# The same for the frontend, with the real pnpm: a test script in a package of
# skali's that fails is never run
frontend_tests_only_the_repos_own_packages() {
    local own=tiles/clubnews/frontend/package.json theirs=skali/frontend/client/package.json status=0
    cp -p "$own" .own-package && cp -p "$theirs" .skali-package || return 1
    jq '.scripts.test = "echo own-package-tested"' .own-package > "$own"
    jq '.scripts.test = "echo skali-package-tested; exit 1"' .skali-package > "$theirs"
    just test --frontend > .frontend-test 2>&1 && grep -q '^.*own-package-tested$' .frontend-test &&
        ! grep -q 'skali-package-tested' .frontend-test || { cat .frontend-test; status=1; }
    mv .own-package "$own"
    mv .skali-package "$theirs"
    return "$status"
}
check "just test --frontend in a variant repo runs no test script of skali's" frontend_tests_only_the_repos_own_packages
# lint and fmt cover the repo's own crates only. One of skali's crates in the
# copy is left misformatted and with a clippy warning, as a variant repo cannot
# mend it; each check puts the files back
untidy='pub fn  untidy (v:&Vec<u8>)->usize{v.len()}'
skali_lib=skali/backend/crates/module-api/src/lib.rs
cp -p "$skali_lib" .skali-lib
lint_leaves_out_skalis_crates() {
    local status=0
    echo "$untidy" >> "$skali_lib"
    just lint || status=1
    cp .skali-lib "$skali_lib" && touch "$skali_lib"
    return "$status"
}
check "just lint in a variant repo checks its own crates only, not skali's" lint_leaves_out_skalis_crates
lint_leaves_out_listed_skali_crates() {
    local status=0
    cp -p Cargo.toml .workspace
    sed -i 's|^members = \[$|&\n    "skali/backend/crates/module-api",|' Cargo.toml
    grep -q 'skali/backend/crates/module-api' Cargo.toml && lint_leaves_out_skalis_crates || status=1
    mv .workspace Cargo.toml
    return "$status"
}
check "just lint leaves out skali's crates also when Cargo.toml lists them as members" \
    lint_leaves_out_listed_skali_crates
# The offer crate of an own tile (ADR 0036) is one of the repo's own crates
own_offer_crate() { # own_offer_crate: a crate in tiles/clubnews/api, listed
    mkdir -p tiles/clubnews/api/src
    printf '[package]\nname = "tile-clubnews-api"\nversion = "0.0.0"\nedition = "2021"\n' > tiles/clubnews/api/Cargo.toml
    sed -i 's|^members = \[$|&\n    "tiles/clubnews/api",|' Cargo.toml
}
lint_checks_the_repos_own_crates() { # lint_checks_the_repos_own_crates <source> <message>
    local status=0
    cp -p Cargo.toml .workspace && cp -p Cargo.lock .repo-lock || return 1
    own_offer_crate
    echo "$1" > tiles/clubnews/api/src/lib.rs
    ! just lint > .own-lint 2>&1 && grep -q -- "$2" .own-lint || { cat .own-lint; status=1; }
    mv .workspace Cargo.toml
    mv .repo-lock Cargo.lock
    rm -r tiles/clubnews/api
    return "$status"
}
check "just lint in a variant repo fails on a misformatted crate of its own" \
    lint_checks_the_repos_own_crates "$untidy" "the code is not formatted"
check "just lint in a variant repo fails on a clippy warning in a crate of its own" \
    lint_checks_the_repos_own_crates 'pub fn untidy(v: &Vec<u8>) -> usize {
    v.len()
}' "ptr.arg"
lint_passes_without_own_crates() {
    local copy status=0
    copy="$(mktemp -d)"
    printf "import '%s/skali/skali.just'\n" "$PWD" > "$copy/justfile"
    printf '[workspace]\nresolver = "2"\nmembers = []\n' > "$copy/Cargo.toml"
    env -C "$copy" just lint || status=1
    rm -rf "$copy"
    return "$status"
}
check "just lint passes a variant repo whose Cargo.toml has no crates of its own" lint_passes_without_own_crates
fmt_leaves_skali_alone() {
    local status=0
    echo "$untidy" >> "$skali_lib"
    cp "$skali_lib" .skali-untidy
    cp -p Cargo.toml .workspace && cp -p Cargo.lock .repo-lock || return 1
    own_offer_crate
    echo "$untidy" > tiles/clubnews/api/src/lib.rs
    just fmt && cmp "$skali_lib" .skali-untidy || { echo "fmt changed skali's crate"; status=1; }
    grep -q '^pub fn untidy(v: &Vec<u8>) -> usize {$' tiles/clubnews/api/src/lib.rs ||
        { echo "fmt left the repo's own crate as it was"; status=1; }
    mv .workspace Cargo.toml
    mv .repo-lock Cargo.lock
    rm -r tiles/clubnews/api
    cp .skali-lib "$skali_lib" && touch "$skali_lib"
    return "$status"
}
check "just fmt in a variant repo changes nothing under skali/, and formats its own crates" fmt_leaves_skali_alone
check "describe lists the new tile's route with its permission" new_tile_route_is_described
# Debug info: line tables for the workspace's own crates, none for dependencies
variant_build_keeps_less_debug_info() {
    local manifest=.skali/app/club/Cargo.toml
    debug_of() { sed -n "/^\[profile\.dev\.package\.$1\]$/{n;p}" "$manifest"; }
    [[ "$(debug_of '"\*"')" == 'debug = false' ]] &&
        [[ "$(debug_of skali-server)" == 'debug = "line-tables-only"' ]] &&
        [[ "$(debug_of tile-clubnews)" == 'debug = "line-tables-only"' ]] ||
        { echo "$manifest lacks the debug settings of the dependencies or of its own crates"; cat "$manifest"; return 1; }
    env -u CARGO_PROFILE_DEV_DEBUG -u CARGO_PROFILE_TEST_DEBUG bash -c \
        'source skali/scripts/lib.sh; env | grep -c "^CARGO_PROFILE_\(DEV\|TEST\)_DEBUG=line-tables-only$" | grep -qx 2' ||
        { echo "the scripts do not export line-tables-only for dev and test"; return 1; }
}
check "the variant build keeps line tables for its own crates and no debug info for dependencies" \
    variant_build_keeps_less_debug_info
# A shared crate is one of skali's crates, in a build whose tiles have it. The
# listing program is only written here, not compiled.
shared_crates_keep_line_tables() {
    local app
    printf '{"tiles": ["context"]}\n' > variants/crawl.json
    app="$(skali/scripts/variant-app.sh crawl --listing)" || return 1
    rm variants/crawl.json
    grep -A 1 -x '\[profile\.dev\.package\.skali-crawling\]' "$app/Cargo.toml" |
        grep -qx 'debug = "line-tables-only"' || { echo "none for skali-crawling"; cat "$app/Cargo.toml"; return 1; }
    ! grep -q 'skali-crawling' .skali/app/club/Cargo.toml ||
        { echo "named in a build without it"; return 1; }
}
check "a build with a shared crate keeps its line tables, one without it does not name it" \
    shared_crates_keep_line_tables
# A module may need another (ADR 0036): the build script asks the program it
# has just compiled
printf '{"tiles": ["calendar"]}\n' > variants/alone.json
panel_config panel-alone.json "Alone" calendar
refuses "just build refuses a variant that lacks a module another needs, naming both" \
    'calendar needs teams.roster, and the module teams is not in this build' just build alone --program-only
rm variants/alone.json panel-alone.json

new_tile_page_is_built() {
    just build club --quiet > /dev/null || return 1
    grep -q 'tiles/clubnews/frontend/src/index' .skali/pages/club.ts &&
        grep -rq '/about' target/variant/club/frontend/assets ||
        { echo "the new tile's page is not in the built frontend"; return 1; }
}
check "a variant tile with a frontend folder builds" new_tile_page_is_built
# The panel app sees the tiles' pages as a declared module only, so the build
# type-checks each tile itself
cp tiles/clubnews/frontend/src/texts/en.ts .texts
echo 'export const wrong: number = "text";' >> tiles/clubnews/frontend/src/texts/en.ts
refuses "a type error in the texts of the variant's own tile stops the build" \
    "clubnews/frontend/src/texts/en.ts.*error TS" just build club
mv .texts tiles/clubnews/frontend/src/texts/en.ts
cp skali/tiles/hello/frontend/src/texts/sv.ts .texts
sed -i '/^  lead:/d' skali/tiles/hello/frontend/src/texts/sv.ts
refuses "a text that a tile of skali's lacks in Swedish stops the build" \
    "hello/frontend/src/texts/sv.ts.*error TS" just build club
mv .texts skali/tiles/hello/frontend/src/texts/sv.ts
# skali/ has a pnpm-workspace.yaml of its own, which Vite takes as the root
dev_server_serves_the_variants_pages() {
    (cd skali/frontend/ui && REPO_DIR="$repo" node --input-type=module -e '
        import { resolveConfig, isFileLoadingAllowed } from "vite";
        const config = await resolveConfig({}, "serve");
        if (!isFileLoadingAllowed(config, process.argv[1])) {
            console.log(`refused: ${process.argv[1]}; allowed: ${config.server.fs.allow}`);
            process.exit(1);
        }' "$repo/tiles/clubnews/frontend/src/index.tsx")
}
check "the dev server of a variant repo may serve the variant's own tile pages" dev_server_serves_the_variants_pages

# One set of compiled dependencies: the program is compiled in target/, only
# the finished binary is under target/variant/<variant>/
variant_build_shares_the_target_tree() {
    rm -rf target/variant/club
    just build club --quiet > /dev/null || return 1
    [[ -x target/variant/club/debug/skali ]] || { echo "no program"; return 1; }
    [[ -x "${CARGO_TARGET_DIR:-target}/debug/skali-club" ]] || { echo "not built in the shared tree"; return 1; }
    [[ ! -e target/variant/club/debug/build ]] || { echo "a tree of its own in target/variant/club"; return 1; }
}
check "the variant builds into the checkout's target tree" variant_build_shares_the_target_tree

# The generated program takes the versions of the repo's lock file on every
# build, not only the first. It is only written here, not compiled: the version
# is a made-up one.
takes_the_repos_new_versions() {
    local app status=0
    skali/scripts/variant-app.sh club --listing > /dev/null || return 1
    cp Cargo.lock .repo-lock
    sed -i '/^name = "serde"$/{n;s/.*/version = "0.0.0-selftest"/}' Cargo.lock
    app="$(skali/scripts/variant-app.sh club --listing)" &&
        grep -A 1 -x 'name = "serde"' "$app/Cargo.lock" | grep -qx 'version = "0.0.0-selftest"' ||
        { echo "the variant's lock file has not the repo's version of serde"; status=1; }
    mv .repo-lock Cargo.lock
    rm -f "$app/Cargo.lock"
    return "$status"
}
check "a version changed in the repo's lock file reaches the variant's" takes_the_repos_new_versions
# The generated program itself is compiled on every build: its files are written
# anew
unchanged_lock_compiles_no_dependency() {
    just build club --quiet > /dev/null || return 1
    skali/scripts/build.sh club --program-only > .built 2>&1 && grep -q 'Finished' .built &&
        ! grep 'Compiling' .built | grep -qv 'Compiling skali-app-club ' || { cat .built; return 1; }
}
check "with an unchanged lock file only the generated program is compiled again" unchanged_lock_compiles_no_dependency

one_target_only() {
    local out
    out="$(just test clubnews 2>&1)" || { echo "$out"; return 1; }
    grep -q 'No page tests were found for clubnews (its Rust tests passed)' <<< "$out" &&
        ! grep -q 'ok   variant' <<< "$out" || { echo "$out"; return 1; }
}
check "just test <target> runs one tile's tests and checks no variant" one_target_only
one_side_only() {
    local out
    out="$(just test --frontend 2>&1)" || { echo "$out"; return 1; }
    ! grep -qE 'test result:|ok   variant' <<< "$out" || { echo "$out"; return 1; }
}
check "just test --frontend runs no cargo tests and checks no variant" one_side_only
refuses "just test refuses an unknown target and names the valid ones" "valid targets: clubnews" just test nosuch
check "just selftest does nothing in a variant repo" just selftest

# The migrations-apply contract test, through the variant program. No source
# file is touched: a change in the folder alone must rebuild the tile.
mig="tiles/clubnews/backend/migrations"
tile_migration() { # tile_migration <file name> <sql>
    printf '%s\n' "$2" > "$mig/$1"
}

# The migrations-apply contract test by itself, on the freshly built variant
contract() {
    just build club --quiet > /dev/null && skali/scripts/contract-migrations.sh club
}

tile_migration 0001_create_member.sql 'CREATE TABLE member (id integer PRIMARY KEY, name text NOT NULL);'
check "a tile with a valid migration passes the contract test" contract

tile_migration 0002_broken.sql 'CREATE TABLEE oops (id integer);'
refuses "a tile with a broken migration fails its tests and the message names the tile" "clubnews" just test clubnews

rm "$mig/0002_broken.sql"
tile_migration 0002_stray.sql 'CREATE TABLE public.stray (id integer);'
refuses "a tile object outside the tile's schema fails the contract test and the message names the object" "public.stray" contract

rm "$mig/0002_stray.sql"
tile_migration 0002_link.sql 'CREATE TABLE link (id integer PRIMARY KEY, greeting integer REFERENCES hello.greeting (id));'
refuses "a foreign key to another tile's schema fails the tile's own test, which runs without the other tile" 'schema .*hello.* does not exist' just test clubnews
refuses "a foreign key to another tile's schema fails the contract test and the message names the object" "hello.greeting" contract

rm "$mig/0002_link.sql"

# The versions the program built now has for the tile
embeds() { # embeds <[[version,description],...]>
    local got
    got="$(just describe club --json | jq -c '[.modules[] | select(.id == "clubnews") | .migrations[] | [.version, .description]]')" || return 1
    [[ "$got" == "$1" ]] || { echo "expected $1, got $got"; return 1; }
}
# A file that is older than the last build, as `mv` can bring one
echo 'SELECT 1;' > .old-migration
touch -d '2000-01-01' .old-migration
embeds_an_old_file() {
    embeds '[[1,"create member"]]' && mv .old-migration "$mig/0002_old.sql" &&
        embeds '[[1,"create member"],[2,"old"]]'
}
check "a migration put into the folder with an old time is built in" embeds_an_old_file
embeds_a_renamed_file() {
    mv "$mig/0002_old.sql" "$mig/0002_renamed.sql" && embeds '[[1,"create member"],[2,"renamed"]]'
}
check "a renamed migration is built in" embeds_a_renamed_file
embeds_without_a_removed_file() {
    rm "$mig/0002_renamed.sql" && embeds '[[1,"create member"]]'
}
check "a removed migration is no longer built in" embeds_without_a_removed_file
# The generated app crate is always compiled: its files are written anew
compiles_no_tile_again() {
    skali/scripts/build.sh club --program-only > .built 2>&1 &&
        grep -q 'Finished' .built && ! grep -q 'Compiling tile-' .built || { cat .built; return 1; }
}
check "without a change to the migrations no tile is compiled again" compiles_no_tile_again
rm "$mig"/*.sql
embeds_none() { embeds '[]'; }
check "a migrations folder with only .gitkeep embeds nothing" embeds_none
mv tiles/clubnews/backend/build.rs .build.rs
refuses "a tile without a build.rs fails to build, and the message says what to add" \
    "cargo:rerun-if-changed=migrations" just build club
mv .build.rs tiles/clubnews/backend/build.rs

setup_installs_psql() {
    grep -q 'need psql || sudo apt-get install -y postgresql-client' skali/scripts/setup.sh
}
check "setup installs psql" setup_installs_psql

fmt_fixes_formatting() {
    printf 'pub fn   badly_formatted( ) -> u8 { 1 }\n' > tiles/clubnews/backend/src/extra.rs
    printf 'pub mod extra;\n' >> tiles/clubnews/backend/src/lib.rs
    ! just lint > /dev/null 2>&1 || { echo "lint passed on a misformatted file"; return 1; }
    just fmt && just lint
}
check "fmt formats the code so that lint passes" fmt_fixes_formatting

described() {
    [[ "$(just describe club --json | jq -c '[.variant, (.modules | map(.id) | sort)]')" == '["club",["clubnews","hello"]]' ]]
}
check "the program reports its variant and exactly its tiles" described

hello_scope_types() {
    [[ "$(just describe club --json | jq -c '.modules[] | select(.id=="hello") | .scope_types')" == '[]' ]]
}
check "describe lists the hello module's scope types" hello_scope_types

# The recipes that only run the program build no frontend
program_only_builds_no_frontend() {
    rm -rf target/variant/club/frontend
    just describe club > /dev/null
    just admin club audit > /dev/null 2>&1 || true
    just mail club test --to x@club.example > /dev/null 2>&1 || true
    just run club --version > /dev/null 2>&1 || true
    [[ ! -e target/variant/club/frontend ]] || { echo "a frontend was built"; return 1; }
}
check "describe, admin, mail and run build the program only" program_only_builds_no_frontend

refuses "admin forwards its arguments to skali admin" "needs --as" just admin club audit
refuses "mail forwards its arguments to skali mail" "needs --as" just mail club test --to x@club.example
refuses "mail says that it uses the local database" "using the local database" env -u SKALI_DATABASE_URL just mail club test --to x@club.example

# one argument with a space stays one; the program answers before any database
refuses "run passes its arguments to the program as they are" "unrecognized subcommand 'two words'" just run club "two words"
# a name split in two would be refused as a stray argument, before any database
refuses "admin-create passes its arguments to the program as they are" "could not connect" \
    env SKALI_DATABASE_URL=postgres://nobody@127.0.0.1:1/none just admin-create club ann@club.example --name "Ann Berg"
refuses "admin passes its arguments to the program as they are" "unrecognized subcommand 'two words'" just admin club "two words"

# A port nothing listens on: the tick is the variant's own program
refuses "tick runs the variant's skali tick on the database it is given" "could not connect" \
    env SKALI_DATABASE_URL=postgres://nobody@127.0.0.1:1/none just tick club

refuses "seed is refused in production" "seeding is refused in production" env SKALI_ENVIRONMENT=production just seed club

refuses "new-tile refuses an id that a generic tile has" "already exists" just new-tile hello
refuses "new-tile refuses an id that is not a slug" "must be lowercase letters and digits" just new-tile Club-News

mkdir -p tiles/hello
refuses "a tile id in both the variant repo and skali stops the build" "exists in more than one place" just build club
rmdir tiles/hello

printf '{"tiles": ["nosuch"]}\n' > variants/broken.json
refuses "a variant that lists an unknown tile stops the build" "tile 'nosuch' not found" just build broken
rm variants/broken.json

refuses "an unknown variant is refused" "no such variant" just build nosuch

# The tile list of a variant is the top-level "tiles" of its file, read as JSON
builds_exactly() { # builds_exactly <file text> <ids as JSON, sorted>
    local got
    printf '%s\n' "$1" > variants/written.json
    got="$(just tiles written --json | jq -c '[.tiles[].id] | sort')" || return 1
    [[ "$got" == "$2" ]] || { echo "tiles: $got"; return 1; }
}
check "only the top-level tiles list of a variant file is read" \
    builds_exactly '{"tiles": ["hello"], "old_tiles": ["clubnews"], "extra": {"tiles": ["clubnews"]}}' '["hello","hello-admin"]'
for text in '{"old_tiles": ["hello"]}' '{"extra": {"tiles": ["hello"]}}' '{"tiles": "hello"}' '["hello"]'; do
    printf '%s\n' "$text" > variants/written.json
    refuses "a variant file without a top-level tiles list is refused, naming the file: $text" \
        'variants/written.json has no top-level "tiles" list' just tiles written
done
printf 'tiles = ["hello"]\n' > variants/written.json
refuses "a variant file that is not valid JSON is refused, naming the file" \
    "variants/written.json is not valid JSON" just tiles written
rm variants/written.json
printf 'tiles = ["hello"]\n' > variants/written.toml
refuses "a variant still in TOML is refused, saying that it is JSON now" \
    "variants/written.toml is TOML.*variants/written.json" just tiles written
rm variants/written.toml

# Both end before docker is used
refuses "package without a variant says so and lists the variants" "usage: just package <variant>.*variants: club" just package
refuses "package refuses an unknown variant and lists the variants" "no such variant: nosuch.*variants: club" just package nosuch

# The values file of a deployment. Both checks end before Docker is used, and
# could not reach it: the daemon named here is not there.
cluster_up() {
    DOCKER_HOST=unix:///nonexistent XDG_DATA_HOME="$repo/.no-cluster" just cluster-up "$@"
}
names_the_missing_values_file() {
    ! cluster_up club > .said 2>&1 &&
        grep -q "$repo/deploy/club/values.yaml is missing" .said &&
        grep -qx ' *address: skali-club.localhost' .said ||
        { cat .said; return 1; }
}
check "cluster-up without a values file names it and shows the smallest one that works" \
    names_the_missing_values_file
mkdir -p deploy/club
printf 'address: skali-club.localhost\nadress: skali-club.localhost\n' > deploy/club/values.yaml
refuses "cluster-up refuses a misspelled value in the values file and names it" "'adress'" cluster_up club
rm -r deploy

# The database recipes, against a stand-in for docker (a system boundary)
fake="$repo/.fake-docker"
rm -rf "$fake"
mkdir -p "$fake/bin"
cat > "$fake/bin/docker" <<'STUB'
#!/usr/bin/env bash
# state: $FAKE_DOCKER/running exists while the container runs
echo "$*" >> "$FAKE_DOCKER/calls"
case "$1" in
    ps) [[ -f "$FAKE_DOCKER/running" ]] && echo "abc123" || true ;;
    run) touch "$FAKE_DOCKER/running"; echo "abc123" ;;
    start) touch "$FAKE_DOCKER/running" ;;
    stop|rm) rm -f "$FAKE_DOCKER/running" ;;
esac
STUB
chmod +x "$fake/bin/docker"
export FAKE_DOCKER="$fake"
db_major="$(bash -c 'source skali/scripts/lib.sh; echo "$SKALI_POSTGRES_MAJOR"')"

db_up_twice() {
    PATH="$fake/bin:$PATH" just db-up > "$fake/first" || return 1
    PATH="$fake/bin:$PATH" just db-up > "$fake/second" || return 1
    grep -q 'postgres://' "$fake/first" && grep -q 'postgres://' "$fake/second" &&
        grep -q "postgres:$db_major" "$fake/calls" &&
        [[ "$(grep -c '^run ' "$fake/calls")" == 1 ]]
}
check "db-up starts Postgres, reports its URL and is safe to run twice" db_up_twice

db_down() {
    PATH="$fake/bin:$PATH" just db-down && [[ ! -f "$fake/running" ]]
}
check "db-down stops the local Postgres" db_down

test_without_database() {
    env -u SKALI_DATABASE_URL PATH="$fake/bin:$PATH" just test
}
refuses "test without any database says how to get one" "just db-up" test_without_database

uses_env_url() {
    env -u SKALI_DATABASE_URL PATH="$fake/bin:$PATH" bash -c \
        'export SKALI_DATABASE_URL=postgres://x@h/db; source skali/scripts/lib.sh; [[ "$(database_url)" == postgres://x@h/db ]]'
}
check "SKALI_DATABASE_URL wins when set" uses_env_url

uses_local_url() {
    PATH="$fake/bin:$PATH" just db-up > /dev/null
    local rc=0
    env -u SKALI_DATABASE_URL PATH="$fake/bin:$PATH" bash -c \
        'source skali/scripts/lib.sh; [[ "$(database_url)" == postgres://* ]]' || rc=$?
    PATH="$fake/bin:$PATH" just db-down
    return $rc
}
check "without SKALI_DATABASE_URL the db-up database is used" uses_local_url

# The panel config, found from where just is invoked, then next to the justfile.
# The folder's name needs escaping wherever a path is written into code.
work="$repo/work \"here\""
mkdir -p "$work" "$repo/elsewhere"

# describes_panel <folder to invoke just in> <panel name> <file>
describes_panel() {
    local got expected
    got="$(cd "$1" && just describe club --json | jq -c '[.panel.name, .panel_file]')" || return 1
    expected="$(jq -cn --arg name "$2" --arg file "$(cd "$(dirname "$3")" && pwd -P)/$(basename "$3")" '[$name, $file]')"
    [[ "$got" == "$expected" ]] || { echo "expected $expected, got $got"; return 1; }
}
panel_config "$work/panel-club.json" "Next to the work" hello
check "the panel config where just is invoked wins over the justfile's" \
    describes_panel "$work" "Next to the work" "$work/panel-club.json"
check "the justfile directory's panel config is used when the invocation directory has none" \
    describes_panel elsewhere "Example Club" panel-club.json

layout_is_baked_in() {
    local program="target/variant/club/debug/skali" name
    just build club --quiet > /dev/null || return 1
    mv panel-club.json panel-club.away
    name="$("$program" describe --json | jq -r '.panel.name')"
    mv panel-club.away panel-club.json
    [[ "$name" == "Example Club" ]] || { echo "without the file the program says: $name"; return 1; }
}
check "the program carries the panel layout and does not read the file at run time" layout_is_baked_in

# A changed file is built in even when it is older than the last build
changed_config_is_rebuilt() {
    cp panel-club.json panel-club.away
    panel_config panel-club.json "Renamed Club" hello
    touch -d '2000-01-01' panel-club.json
    describes_panel . "Renamed Club" panel-club.json
    local rc=$?
    mv panel-club.away panel-club.json
    return $rc
}
check "a changed panel config is built in" changed_config_is_rebuilt

# The language the start page states, which the page is drawn in when the
# server cannot be asked: that of the panel config, as built and as `just dev`
# serves it
built_start_page() { # built_start_page: the built start page's language
    just build club --quiet > /dev/null || return 1
    sed -n 's/.*<html lang="\([^"]*\)".*/\1/p' target/variant/club/frontend/index.html
}
served_start_page() { # served_start_page: the same from Vite's dev server
    (cd skali/frontend/ui && SKALI_PAGES="$repo/.skali/pages/club.ts" node --input-type=module -e '
        import { readFileSync } from "node:fs";
        import { createServer } from "vite";
        const server = await createServer({ logLevel: "silent", server: { middlewareMode: true, ws: false } });
        const page = await server.transformIndexHtml("/", readFileSync("index.html", "utf8"));
        console.log(/<html lang="([^"]*)"/.exec(page)?.[1]);
        await server.close();')
}
start_page_states() { # start_page_states <built_start_page|served_start_page>
    local of="$1" none swedish rc=0
    cp panel-club.json panel-club.away
    none="$(built_start_page)" && { [[ "$of" == built_start_page ]] || none="$("$of")"; } || rc=1
    jq '.language = "sv"' panel-club.away > panel-club.json
    swedish="$(built_start_page)" && { [[ "$of" == built_start_page ]] || swedish="$("$of")"; } || rc=1
    mv panel-club.away panel-club.json
    [[ $rc == 0 && "$none $swedish" == "en sv" ]] || { echo "expected en sv, got $none $swedish"; return 1; }
}
check "the built start page states the panel config's language, or en" start_page_states built_start_page
check "the dev server serves a start page with the same language" start_page_states served_start_page

# The server and the kit each know the languages; the check of a built
# variant's pages, which `just test` runs, compares the two
differing_languages_are_named() {
    just build club --quiet > /dev/null || return 1
    local kit=skali/frontend/kit/src/language.ts out rc=0
    cp "$kit" .kit-languages
    sed -i 's/\["en", "sv"\]/["en", "da"]/' "$kit"
    out="$(skali/scripts/contract-pages.sh club 2>&1)" && rc=1
    mv .kit-languages "$kit"
    [[ $rc == 0 ]] &&
        grep -qF "the server knows the language 'sv', which the kit does not" <<< "$out" &&
        grep -qF "the kit knows the language 'da', which the server does not" <<< "$out" ||
        { echo "$out"; return 1; }
}
check "the page check fails and names the languages that the server and the kit do not share" \
    differing_languages_are_named

# just dev's ports: begin
# The selftest has ports of its own, since `just dev` refuses a taken one and a
# copy may be running on this machine.
free_port() {
    node -e 'const server = require("net").createServer();
        server.listen(0, "127.0.0.1", () => { console.log(server.address().port); server.close(); });'
}
SKALI_PUBLIC_URL="http://localhost:$(free_port)"
SKALI_ADDR="127.0.0.1:$(free_port)"
export SKALI_PUBLIC_URL SKALI_ADDR
# holding <address> <port> <command...>: runs the command while the port is
# listened on. A port that something else holds is taken all the same.
holding() {
    node -e 'const [host, port, command, ...args] = process.argv.slice(1);
        const run = () => process.exit(require("child_process").spawnSync(command, args, { stdio: "inherit" }).status ?? 1);
        require("net").createServer().once("error", run).listen(Number(port), host, run);' "$@"
}
# The variant cannot be built, so a message about the port came before the build
printf '{"tiles": ["nosuch"]}\n' > variants/broken.json
port="$(free_port)"
# localhost may be ::1 only
refuses "just dev refuses a taken frontend port before it builds, and names the settings" \
    "port $port, for the frontend, is taken.*SKALI_PUBLIC_URL.*SKALI_ADDR.*SKALI_DATABASE_URL" \
    holding ::1 "$port" env SKALI_PUBLIC_URL="http://localhost:$port" just dev broken
refuses "just dev refuses a taken program port" "port $port, for the program, is taken.*SKALI_ADDR" \
    holding 127.0.0.1 "$port" env SKALI_ADDR="127.0.0.1:$port" just dev broken
refuses "without SKALI_PUBLIC_URL the frontend's port is 5173" "port 5173, for the frontend" \
    holding ::1 5173 env -u SKALI_PUBLIC_URL just dev broken
for url in "http://club.example:5174" "https://localhost:5174" "http://localhost"; do
    refuses "just dev refuses SKALI_PUBLIC_URL=$url" "cannot serve SKALI_PUBLIC_URL=$url" \
        env SKALI_PUBLIC_URL="$url" just dev broken
done
rm variants/broken.json
# just dev's ports: end

panel_config "$work/panel-club.json" "Example Club" nosuch nosuch
for command in "build club" "describe club" "dev club"; do
    # no database: a dev that did not stop at the config must not serve
    refuses "just $command stops on a panel config that does not fit" "unknown tile 'nosuch'" \
        env -C "$work" SKALI_DATABASE_URL=no-database PATH="$fake/bin:$PATH" just $command
done
lists_every_problem() {
    ! (cd "$work" && just build club) > .panel-output 2>&1 || return 1
    grep -q "unknown tile 'nosuch'" .panel-output && grep -q "listed twice" .panel-output &&
        grep -qF 'work "here"/panel-club.json' .panel-output || { cat .panel-output; return 1; }
}
check "every problem of the panel config is listed, with the file" lists_every_problem
rm -r "$work"

mv panel-club.json panel-club.away
no_variant_uses_panel_skali() {
    panel_config panel-skali.json "No variant given" hello
    # stops at the database, after the build
    ! SKALI_DATABASE_URL=no-database PATH="$fake/bin:$PATH" just dev > .dev-output 2>&1 || return 1
    local name
    name="$(target/variant/club/debug/skali describe --json | jq -r '.panel.name')"
    [[ "$name" == "No variant given" ]] || { cat .dev-output; return 1; }
}
check "panel-skali.json is used when no variant is given" no_variant_uses_panel_skali

# panel-skali.json is still there: it does not stand in for a named variant
no_config_names_file_and_folders() {
    ! (cd elsewhere && just build club) > .panel-output 2>&1 || return 1
    local folder
    folder="$(pwd -P)"
    grep -qF "panel-club.json is neither in $folder/elsewhere " .panel-output &&
        grep -qF "nor in $folder " .panel-output || { cat .panel-output; return 1; }
}
check "without a panel config the build stops and names the file and both directories" no_config_names_file_and_folders
mv panel-club.away panel-club.json
rm panel-skali.json

# no panel-skali.json: a variant repo need not have one
no_variant_falls_back_to_the_variants_panel() {
    # stops at the database, after the build
    ! SKALI_DATABASE_URL=no-database PATH="$fake/bin:$PATH" just dev > .dev-output 2>&1 || return 1
    local name
    name="$(target/variant/club/debug/skali describe --json | jq -r '.panel.name')"
    [[ "$name" == "Example Club" ]] || { cat .dev-output; return 1; }
}
check "without panel-skali.json, just dev without a variant uses the variant's panel config" \
    no_variant_falls_back_to_the_variants_panel

# a named variant never takes panel-skali.json in place of its own file
panel_config panel-skali.json "No variant given" hello
mv panel-club.json panel-club.away
refuses "just dev <variant> does not fall back to panel-skali.json" "no panel config: panel-club.json is neither" \
    env SKALI_DATABASE_URL=no-database PATH="$fake/bin:$PATH" just dev club
mv panel-club.away panel-club.json
rm panel-skali.json
PATH="$fake/bin:$PATH" just db-down > /dev/null

# Which variant `just dev` starts without a name. One variant is the check of
# panel-skali.json above. These stop before anything is built: the demo lists a
# tile that does not exist, so the message shows that it was the one chosen.
dev_without_a_name() {
    env SKALI_DATABASE_URL=no-database PATH="$fake/bin:$PATH" just dev
}
printf '{"tiles": ["hello"]}\n' > variants/second.json
refuses "just dev without a variant names them when there are several and no demo" \
    "just dev <variant>.*variants: club second" dev_without_a_name
printf '{"tiles": ["onlyindemo"]}\n' > variants/demo.json
refuses "just dev without a variant starts the demo when there are several" \
    "tile 'onlyindemo' not found" dev_without_a_name
rm variants/second.json variants/demo.json
mv variants variants.away
refuses "just dev in a repo without variants says so" "no variants" dev_without_a_name
mv variants.away variants

# In skali itself the demo has every tile. That a variant repo is not asked for
# it is shown by "test without any database" above: it has no demo.
mkdir -p skali/tiles/orphan/backend skali/tiles/leftover/node_modules
touch skali/tiles/orphan/backend/Cargo.toml
skali_test_without_database() {
    env -C skali -u SKALI_DATABASE_URL PATH="$fake/bin:$PATH" just test "$@"
}
names_only_the_missing_tile() {
    ! skali_test_without_database > .orphan-output 2>&1 || return 1
    grep -q 'variants/demo.json.*orphan' .orphan-output && ! grep -q leftover .orphan-output ||
        { cat .orphan-output; return 1; }
}
check "a tile missing from the demo fails skali's test, named, before a database is needed" \
    names_only_the_missing_tile
for scope in "hello --rust" "--rust --no-variants"; do
    refuses "just test $scope does not ask for a complete demo" "just db-up" \
        skali_test_without_database $scope
done
rm -r skali/tiles/orphan skali/tiles/leftover

# The tiles of a build are listed also without a panel config
mv panel-club.json panel-club.away
listed_without_a_config() {
    local got
    got="$(just tiles club --json | jq -c '[.panel_config.state, [.tiles[] | [.id, has("on_panel")]]]')" || return 1
    [[ "$got" == '["missing",[["hello",false],["hello-admin",false],["clubnews",false]]]' ]] || { echo "$got"; return 1; }
    just tiles club | grep -q '^panel config: missing$'
}
check "just tiles lists the tiles when the panel config is missing" listed_without_a_config
listed_with_a_config_that_does_not_fit() {
    local got
    panel_config panel-club.json "Example Club" nosuch
    got="$(just tiles club --json | jq -c '[.panel_config.state, (.panel_config.problems | length), (.tiles | length)]')" || return 1
    [[ "$got" == '["invalid",1,3]' ]] || { echo "$got"; return 1; }
    just tiles club | grep -q "unknown tile 'nosuch'"
}
check "just tiles lists the tiles and the problems of a panel config that does not fit" listed_with_a_config_that_does_not_fit
rm panel-club.json
mv panel-club.away panel-club.json
listed_with_the_panel() {
    local got
    got="$(just tiles club --json | jq -c '[.panel_config.state, [.tiles[] | [.id, .on_panel]]]')" || return 1
    [[ "$got" == '["ok",[["hello",true],["hello-admin",false],["clubnews",true]]]' ]] || { echo "$got"; return 1; }
}
check "just tiles says which tiles the panel config lists" listed_with_the_panel

# The first panel config
mv panel-club.json panel-club.away
printf '{ "name": "Shadow", "tiles": [] }\n' > elsewhere/panel-club.json
refuses "just panel-init refuses when a config where just is invoked would be taken first" \
    "elsewhere/panel-club.json" env -C elsewhere just panel-init club
check "and writes none in the justfile's folder" test ! -e panel-club.json
rm elsewhere/panel-club.json
creates_a_config_that_builds() {
    local got
    (cd elsewhere && just panel-init club) || return 1
    got="$(jq -c '[(keys), [.tiles[] | .id]]' panel-club.json)" || return 1
    [[ "$got" == '[["name","tiles"],["hello","hello-admin","clubnews"]]' ]] || { echo "$got"; return 1; }
    just build club --quiet
}
check "just panel-init writes every tile in declaration order and the variant builds with it" creates_a_config_that_builds
printf '\n' >> panel-club.json
cp panel-club.json .panel-written
refuses "just panel-init refuses to overwrite" "already exists" just panel-init club
check "and leaves the file as it was" cmp panel-club.json .panel-written
mv panel-club.away panel-club.json

# The build note on tiles the config leaves out: hello-admin here
noted() { grep -c '^note: not on the panel.*: hello-admin$' "$1"; }
build_names_unlisted_tiles() {
    just build club --quiet > .note-out 2> .note-err || return 1
    [[ "$(noted .note-err)" == 1 ]] && ! grep -q 'not on the panel' .note-out || { cat .note-err; return 1; }
}
check "just build names the tiles that are not on the panel, once, on stderr" build_names_unlisted_tiles
describe_stays_json() {
    just describe club --json 2> .note-err | jq -e '.variant == "club"' > /dev/null || return 1
    ! grep -q 'not on the panel' .note-err
}
check "just describe --json stays valid JSON and gives no note" describe_stays_json
dev_names_unlisted_tiles() {
    # stops at the database, after the build
    ! SKALI_DATABASE_URL=no-database PATH="$fake/bin:$PATH" just dev club > .note-out 2> .note-err || return 1
    [[ "$(noted .note-err)" == 1 ]] && ! grep -q 'not on the panel' .note-out || { cat .note-err; return 1; }
}
check "just dev names them too" dev_names_unlisted_tiles
PATH="$fake/bin:$PATH" just db-down > /dev/null

dev_brings_up_the_database_migrates_then_serves() {
    local up migrate serve
    up="$(grep -n 'db.sh" up' skali/scripts/dev.sh | head -1 | cut -d: -f1)"
    migrate="$(grep -n 'skali" migrate' skali/scripts/dev.sh | head -1 | cut -d: -f1)"
    serve="$(grep -n 'skali" serve' skali/scripts/dev.sh | head -1 | cut -d: -f1)"
    [[ -n "$up" && -n "$migrate" && -n "$serve" && "$up" -lt "$migrate" && "$migrate" -lt "$serve" ]]
}
check "just dev brings up the database, migrates, then serves" dev_brings_up_the_database_migrates_then_serves

ci_uses_same_version() {
    grep -q "image: postgres:$db_major\$" skali/.github/workflows/ci.yml
}
check "CI runs the same Postgres major version" ci_uses_same_version

ci_installs_the_pinned_helm() {
    local version
    version="$(bash -c 'source skali/scripts/lib.sh; echo "$SKALI_HELM_VERSION"')"
    grep -q "^ *version: $version\$" skali/.github/workflows/ci.yml
}
check "CI installs the pinned version of helm" ci_installs_the_pinned_helm

ci_passes_url_and_runs_only_just_ci_gate() {
    local workflow=skali/.github/workflows/ci.yml
    # The toolchain and the system packages the tests need, then the recipe;
    # the release job's only step of its own is its recipe
    local expected=$'rustup toolchain install --no-self-update\nsudo apt-get update -q && sudo apt-get install -y pandoc poppler-utils\nscripts/zizmor-install.sh\njust ci-gate\njust release'
    grep -q 'SKALI_DATABASE_URL:' "$workflow" &&
        [[ "$(sed -n 's/^ *\(- \)\?run: //p' "$workflow")" == "$expected" ]]
}
check "CI passes SKALI_DATABASE_URL and, after installing the toolchain, pandoc and poppler, runs only just ci-gate, and just release" \
    ci_passes_url_and_runs_only_just_ci_gate

# A job of the workflow, its comments left out
ci_job() { # ci_job <name>
    sed -n "/^  $1:\$/,/^  [a-z-]*:\$/p" skali/.github/workflows/ci.yml | grep -v '^ *#'
}
ci_releases_only_after_ci_on_main() {
    local job
    job="$(ci_job release)"
    grep -qx '    needs: check' <<< "$job" &&
        grep -qx "    if: github.event_name == 'push' && github.ref == 'refs/heads/main'" <<< "$job" ||
        { echo "$job"; return 1; }
}
check "CI releases only after its check has passed on a push to main" ci_releases_only_after_ci_on_main
only_the_release_job_may_write() {
    local workflow=skali/.github/workflows/ci.yml job
    job="$(ci_job release)"
    [[ "$(sed -n '/^permissions:$/,/^[a-z]*:$/p' "$workflow" | grep '^ ')" == '  contents: read' ]] ||
        { echo "the workflow's own permissions are not to read only"; return 1; }
    [[ "$(grep -c ': write$' "$workflow")" == 2 ]] && grep -qx '      contents: write' <<< "$job" &&
        ! grep -q 'pull-requests' "$workflow" &&
        grep -qx '      packages: write' <<< "$job" && grep -qx '      checks: read' <<< "$job" ||
        { echo "$job"; return 1; }
}
check "only the release job may write packages and releases, it says so itself, and no job has pull-requests" only_the_release_job_may_write

ci_takes_rust_from_the_toolchain_file() {
    local workflow=skali/.github/workflows/ci.yml
    grep -q 'run: rustup toolchain install' "$workflow" &&
        ! grep -qE 'rust-toolchain@|toolchain:|RUSTUP_TOOLCHAIN' "$workflow" &&
        # any full version but helm's, which is written vX.Y.Z, and just's
        ! grep -v 'just-version:' "$workflow" | grep -qE '(^|[^v.0-9])[0-9]+\.[0-9]+\.[0-9]+'
}
check "CI takes the Rust version from rust-toolchain.toml only" ci_takes_rust_from_the_toolchain_file

# The Rust step of setup, against a stand-in for rustup (a system boundary)
setup_installs_the_pinned_toolchain() {
    local bin="$PWD/.fake-rust" log="$PWD/.rustup-calls" channel
    mkdir -p "$bin"
    : > "$log"
    printf '#!/usr/bin/env bash\necho "$*" >> "%s"\n' "$log" > "$bin/rustup"
    chmod +x "$bin/rustup"
    channel="$(sed -n 's/^channel = "\(.*\)"$/\1/p' skali/rust-toolchain.toml)"
    grep -q 'scripts/rust-toolchain.sh' skali/scripts/setup.sh || { echo "setup does not call it"; return 1; }
    (cd skali && PATH="$bin:$PATH" scripts/rust-toolchain.sh) || return 1
    [[ "$(cat "$log")" == "toolchain install $channel --no-self-update --component rustfmt,clippy" ]] ||
        { cat "$log"; return 1; }
}
check "setup installs the pinned toolchain and its components" setup_installs_the_pinned_toolchain

# A variant repo's own folder does not see skali/rust-toolchain.toml: it links it
a_variant_repo_links_the_pin() {
    local script="skali/scripts/rust-toolchain.sh" link="ln -s skali/rust-toolchain.toml rust-toolchain.toml" out
    out="$(SKALI_DIR="$PWD/skali" REPO_DIR="$PWD" PATH="$PWD/.fake-rust:$PATH" "$script" 2>&1)" || return 1
    grep -qF "$link" <<< "$out" || { echo "no word of the link: $out"; return 1; }
    $link || return 1
    out="$(SKALI_DIR="$PWD/skali" REPO_DIR="$PWD" PATH="$PWD/.fake-rust:$PATH" "$script" 2>&1)" || return 1
    ! grep -q 'warning' <<< "$out" || { echo "$out"; return 1; }
    rustup show active-toolchain -v 2>&1 | grep -qF "$PWD/rust-toolchain.toml" ||
        { rustup show active-toolchain -v; return 1; }
}
check "a variant repo picks up the pin by linking skali's toolchain file, and setup says so" \
    a_variant_repo_links_the_pin
rm -rf .fake-rust .rustup-calls rust-toolchain.toml

setup_installs_docker_ce_from_docker() {
    grep -q 'https://download.docker.com/linux/' skali/scripts/setup.sh &&
        grep -q 'apt-get install -y docker-ce docker-ce-cli containerd.io' skali/scripts/setup.sh &&
        ! grep -q 'apt-get install -y docker.io' skali/scripts/setup.sh
}
check "setup installs docker-ce from Docker's own apt repository, not Ubuntu's docker.io" setup_installs_docker_ce_from_docker

setup_replaces_ubuntus_docker() {
    grep -q 'for old in docker.io ' skali/scripts/setup.sh &&
        grep -q 'sudo apt-get remove -y "$old"' skali/scripts/setup.sh
}
check "setup replaces Ubuntu's docker.io with docker-ce" setup_replaces_ubuntus_docker

setup_installs_gh_from_github() {
    grep -q 'https://cli.github.com/packages' skali/scripts/setup.sh &&
        ! grep -q 'need gh || sudo apt-get install -y gh' skali/scripts/setup.sh
}
check "setup installs gh from GitHub's own apt repository, upgrading Ubuntu's" setup_installs_gh_from_github

setup_lets_the_user_run_docker() {
    grep -q 'usermod -aG docker' skali/scripts/setup.sh
}
check "setup lets the user run Docker without sudo" setup_lets_the_user_run_docker

# The Claude Code plugins the repo enables, installed by setup
plugins_installs_what_the_repo_enables() {
    local bin="$PWD/.fake-bin" log="$PWD/.claude-calls"
    mkdir -p "$bin"
    : > "$log"
    printf '#!/usr/bin/env bash\necho "$*" >> "%s"\n' "$log" > "$bin/claude"
    chmod +x "$bin/claude"
    (cd skali && PATH="$bin:$PATH" scripts/plugins.sh) > /dev/null || return 1
    grep -qx 'plugin marketplace add anthropics/claude-plugins-official' "$log" &&
        grep -qx 'plugin marketplace add yanctab/yanctab-claude-marketplace' "$log" &&
        grep -qx 'plugin install frontend-design@claude-plugins-official --scope project' "$log" &&
        grep -qx 'plugin install skali-dev@yanctab-marketplace --scope project' "$log" &&
        ! grep -q 'ywflow-dev' "$log" || { cat "$log"; return 1; }
}
check "plugins.sh adds the marketplaces and installs exactly the plugins .claude/settings.json enables" plugins_installs_what_the_repo_enables
plugins_refuses_an_unknown_marketplace() {
    mkdir -p .claude
    printf '{"enabledPlugins": {"thing@elsewhere": true}}\n' > .claude/settings.json
    PATH="$PWD/.fake-bin:$PATH" skali/scripts/plugins.sh
}
refuses "plugins.sh refuses a plugin from a marketplace it has no source for" "elsewhere" plugins_refuses_an_unknown_marketplace
rm -rf .claude .fake-bin .claude-calls
setup_installs_the_plugins() {
    grep -q 'scripts/plugins.sh' skali/scripts/setup.sh &&
        grep -q 'script: "just setup"' skali/ywflow.yaml &&
        ! grep -q 'apt install' skali/ywflow.yaml
}
check "just setup installs the plugins, and ywflow setup runs just setup" setup_installs_the_plugins

# Tiles embed their migrations at compile time
hello_embeds_with_one_call() {
    grep -q 'skali_module_api::embed_migrations!("migrations")' skali/tiles/hello/backend/src/lib.rs &&
        [[ "$(sed -n '/^\[dependencies\]/,/^$/p' skali/tiles/hello/backend/Cargo.toml | grep -c '=')" == 1 ]] &&
        sed -n '/^\[dependencies\]/,/^$/p' skali/tiles/hello/backend/Cargo.toml | grep -q '^skali-module-api = '
}
check "hello embeds its migrations with one module-api call and depends on module-api only" hello_embeds_with_one_call

program_carries_the_sql() {
    just build club --quiet > /dev/null || return 1
    local program="target/variant/club/debug/skali"
    grep -aq 'CREATE TABLE greeting' "$program" || { echo "the program does not contain the SQL"; return 1; }
    # the files are gone, and the program still knows its migrations
    mv skali/tiles/hello/backend/migrations skali/tiles/hello/backend/migrations.away
    local listed
    listed="$("$program" describe --json | jq -c '[.modules[] | select(.id == "hello") | .migrations[0].version]')"
    mv skali/tiles/hello/backend/migrations.away skali/tiles/hello/backend/migrations
    [[ "$listed" == "[1]" ]]
}
check "the built program contains the SQL and does not read migration files at run time" program_carries_the_sql

# a generic tile, in the submodule, also sees a new file by itself
misnamed_migration_stops_the_build() {
    touch skali/tiles/hello/backend/migrations/Bad-Name.sql
    just build club
}
refuses "a misnamed migration file fails the build and the message names it" "Bad-Name.sql" misnamed_migration_stops_the_build
rm skali/tiles/hello/backend/migrations/Bad-Name.sql

# cluster-trust: begin
# The authority, the home folder and sudo are all stand-ins (system
# boundaries), so nothing of this machine's trust is read or changed.
trust="$repo/.trust"
rm -rf "$trust"
mkdir -p "$trust/bin" "$trust/home"
cat > "$trust/bin/sudo" <<'STUB'
#!/usr/bin/env bash
# only records what was asked for: nothing is run
echo "$*" >> "$TRUST/sudo-calls"
STUB
chmod +x "$trust/bin/sudo"
cluster_trust() { # cluster_trust [PATH]: just cluster-trust among the stand-ins
    env TRUST="$trust" HOME="$trust/home" XDG_DATA_HOME="$trust/data" XDG_CONFIG_HOME="$trust/home/.config" \
        PATH="${1:-$trust/bin:$PATH}" just cluster-trust
}

refuses "cluster-trust without an authority says to run cluster-up first" "run 'just cluster-up' first" cluster_trust
nothing_changed() {
    [[ ! -e "$trust/sudo-calls" && -z "$(ls -A "$trust/home")" ]] ||
        { echo "something was changed"; ls -A "$trust/home"; cat "$trust/sudo-calls"; return 1; }
}
check "cluster-trust without an authority changes nothing" nothing_changed
# an authority of the test's own
mkdir -p "$trust/data/skali/authority"
new_authority() {
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 \
        -subj "/CN=skali local authority" -keyout "$trust/data/skali/authority/ca.key" \
        -out "$trust/data/skali/authority/ca.crt" 2> /dev/null
}
new_authority

# a PATH with what the recipe needs so far, but no certutil
mkdir -p "$trust/without-certutil"
for tool in bash sh env just dirname cat update-ca-certificates; do
    ln -s "$(PATH="$PATH:/usr/sbin" command -v "$tool")" "$trust/without-certutil/$tool"
done
refuses "cluster-trust without certutil names just setup" "certutil is not installed: run 'just setup'" \
    cluster_trust "$trust/bin:$trust/without-certutil"
check "cluster-trust without certutil changes nothing" nothing_changed
setup_installs_certutil() {
    grep -q 'need certutil || sudo apt-get install -y libnss3-tools' skali/scripts/setup.sh
}
check "setup installs certutil" setup_installs_certutil
adds_to_the_machine() {
    local certificate="$trust/data/skali/authority/ca.crt" expected
    rm -f "$trust/sudo-calls"
    cluster_trust > "$trust/output" || { cat "$trust/output"; return 1; }
    expected="install -m 0644 $certificate /usr/local/share/ca-certificates/skali-local-authority.crt
update-ca-certificates"
    [[ "$(cat "$trust/sudo-calls")" == "$expected" ]] || { cat "$trust/sudo-calls"; return 1; }
}
check "cluster-trust adds the certificate, not the key, to the machine's trusted ones" adds_to_the_machine
says_what_it_will_change_first() {
    local before
    before="$(sed -n '1,/sudo will ask/p' "$trust/output")"
    grep -q '/usr/local/share/ca-certificates/skali-local-authority.crt' <<< "$before" &&
        grep -q "$trust/home/.pki/nssdb" <<< "$before" &&
        grep -q 'sudo will ask' <<< "$before" || { cat "$trust/output"; return 1; }
}
check "cluster-trust says beforehand what it will change and that it asks for sudo" says_what_it_will_change_first
# the browsers' stores as browsers leave them: Firefox profiles, one of a
# snap, and a Chromium snap
firefox_profiles=(.mozilla/firefox/one.default snap/firefox/common/.mozilla/firefox/two.default
    .config/mozilla/firefox/three.default)
for profile in "${firefox_profiles[@]}"; do
    mkdir -p "$trust/home/$profile"
    certutil -N -d "sql:$trust/home/$profile" --empty-password
done
mkdir -p "$trust/home/snap/chromium/current"
# every store trusts the authority of now, for web sites, and holds no other
browsers_trust_the_authority() {
    cluster_trust > "$trust/output" || { cat "$trust/output"; return 1; }
    local store listed
    for store in .pki/nssdb snap/chromium/current/.pki/nssdb "${firefox_profiles[@]}"; do
        listed="$(certutil -L -d "sql:$trust/home/$store")" || return 1
        [[ "$(grep -c '^skali local authority  *C,, *$' <<< "$listed")" == 1 ]] ||
            { echo "$store: $listed"; return 1; }
        [[ "$(certutil -L -d "sql:$trust/home/$store" -n 'skali local authority' -a | tr -d '\r')" == \
            "$(cat "$trust/data/skali/authority/ca.crt")" ]] || { echo "$store: another certificate"; return 1; }
    done
}
check "cluster-trust adds the authority to the user's browsers" browsers_trust_the_authority
check "cluster-trust is safe to run again" browsers_trust_the_authority
new_authority
check "cluster-trust replaces an authority that was made anew" browsers_trust_the_authority
# cluster-trust: end

# cluster-run: begin
# kubectl and the program in the container are stand-ins (system boundaries):
# `exec` runs what follows `--` here, so no cluster is needed.
run="$repo/.cluster-run"
rm -rf "$run"
mkdir -p "$run/bin" "$run/data/skali"
touch "$run/data/skali/kubeconfig"
cat > "$run/bin/kubectl" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$RUN/kubectl-calls"
while [[ $# -gt 0 && "$1" != -- ]]; do
    [[ "$1" == exec ]] && is_exec=1
    shift
done
if [[ -z "${is_exec:-}" ]]; then
    # the only deployment there is
    grep -q -- '-n skali-demo ' <<< "$(tail -n 1 "$RUN/kubectl-calls")" && exit 0
    echo 'Error from server (NotFound): namespaces not found' >&2
    exit 1
fi
shift
exec "$@"
STUB
cat > "$run/bin/skali" <<'STUB'
#!/usr/bin/env bash
printf '[%s]\n' "$@"
echo "log format: ${SKALI_LOG_FORMAT:-unset}" >&2
exit "${SKALI_EXIT:-0}"
STUB
chmod +x "$run/bin/kubectl" "$run/bin/skali"
cluster_run() { # cluster_run <variant> <args...>: just cluster-run among the stand-ins
    env RUN="$run" XDG_DATA_HOME="$run/data" PATH="$run/bin:$PATH" just cluster-run "$@"
}
runs_in_the_api_container() {
    rm -f "$run/kubectl-calls"
    [[ "$(cluster_run demo admin create --email ann@club.example)" == $'[admin]\n[create]\n[--email]\n[ann@club.example]' ]] &&
        grep -q -- "^--kubeconfig $run/data/skali/kubeconfig -n skali-demo exec deploy/api -c api -- " "$run/kubectl-calls" ||
        { cat "$run/kubectl-calls"; return 1; }
}
check "cluster-run runs skali in the api container of the variant, with the cluster's own kubeconfig" \
    runs_in_the_api_container
passes_the_command_through() {
    local status=0
    SKALI_EXIT=3 cluster_run demo calendar sync "Club feed" > "$run/out" 2> "$run/err" || status=$?
    [[ $status -eq 3 && "$(cat "$run/out")" == $'[calendar]\n[sync]\n[Club feed]' ]] &&
        grep -qx "log format: pretty" "$run/err" ||
        { echo "status $status"; cat "$run/out" "$run/err"; return 1; }
}
check "cluster-run keeps arguments whole, stdout and the exit code the command's, and errors readable" \
    passes_the_command_through
refuses "cluster-run with a variant that is not installed names just cluster-up" \
    "skali-club is not installed in the local cluster, or the cluster does not run: run 'just cluster-up club'" \
    cluster_run club tick
refuses "cluster-run without a cluster says so and names just cluster-up" \
    "there is no local cluster: run 'just cluster-up demo'" \
    env RUN="$run" XDG_DATA_HOME="$run/nothing" PATH="$run/bin:$PATH" just cluster-run demo tick
# cluster-run: end

# A variant repo has the recipes, but no test environment
refuses "argocd-up is refused in a variant repo" "only skali itself has a test environment" just argocd-up
refuses "try is refused in a variant repo" "only skali itself has a test environment" just try
refuses "release in a variant repo says that it has none" "only skali itself has releases" just release
refuses "deploy in a variant repo says that it has no releases" "only skali itself has releases" just deploy v0.1.0

# the page tests of `just test <tile>`, in a temporary repo of its own
skali/scripts/selftest-test.sh || failed=$((failed + 1))
# clean and clean-worktrees, in temporary repos of their own
skali/scripts/selftest-clean.sh || failed=$((failed + 1))
# status, logs and a failed cluster-up, among stand-ins for the cluster's tools
skali/scripts/selftest-status.sh || failed=$((failed + 1))
# just try and just argocd-up, against a local remote, without a cluster
skali/scripts/selftest-argocd.sh || failed=$((failed + 1))
# whether to release, the number and the steps of just release
skali/scripts/selftest-release.sh || failed=$((failed + 1))
# just github-settings, against recorded answers from GitHub
skali/scripts/selftest-github-settings.sh || failed=$((failed + 1))
# secrets and the backup storage, with keys made for the test
skali/scripts/selftest-secrets.sh || failed=$((failed + 1))
# just db-restore and just db-remove, among stand-ins for the cluster's tools
skali/scripts/selftest-db-restore.sh || failed=$((failed + 1))
# just up, just down and just ready, among stand-ins for Docker and the database
skali/scripts/selftest-up.sh || failed=$((failed + 1))
# just db-sweep, among stand-ins for psql and Docker
skali/scripts/selftest-db-sweep.sh || failed=$((failed + 1))
# the boundary check's word lists, in a temporary repo with a worktree
skali/scripts/selftest-boundary.sh || failed=$((failed + 1))

if [[ $failed -ne 0 ]]; then
    echo "$failed selftest check(s) failed."
    exit 1
fi
