#!/usr/bin/env bash
# Tests which page tests `just test <tile>` runs, the way a variant repo uses
# the recipe, in a temporary repo outside this one. pnpm is a stand-in (a
# system boundary) that records what it was asked to run. Part of `just selftest`.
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

if [[ $failed -ne 0 ]]; then
    echo "$failed selftest check(s) failed."
    exit 1
fi
