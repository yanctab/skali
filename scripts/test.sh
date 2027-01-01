#!/usr/bin/env bash
# Runs the tests: the crates' own tests, the frontend's, then the variant
# checks (ADR 0029). Every variant's tile list and panel config are checked;
# the test variant, which has every tile, is built in full and asked to
# describe itself, which must list exactly its tiles, and its page registry
# must hold exactly their pages. In the skali repo the test variant is the
# demo, which must list every tile, and whose tiles' texts must be in both
# languages, their titles and descriptions included (tile-texts.sh); a full run
# ends with the chart test (chart-test.sh) and the browser smoke test
# (smoke.sh). A variant repo's test variant is generated, in .skali/test/.
#
#   test.sh [target] [--rust | --frontend] [--no-variants]
#   test.sh --smoke
#
# A target (a tile or a crate) runs only its tests, and no variant checks.
# --rust and --frontend run one side's tests. The variant checks go with the
# Rust side, so --frontend leaves them out, as does --no-variants.
# A variant repo runs the tests of its own crates and frontend packages only.
# --smoke runs only the browser smoke test (skali only), and goes alone.
#
# A tile's page tests are the test files in frontend/ui/src that import from
# the tile's frontend, found on every run. Only a file's own imports count: a
# test that reaches a tile through another file, or only globs tile sources,
# is not one of its page tests. A full run has them all anyway. A tile with no
# page tests and no `test` script of its own is said to have none.
#
# The Rust tests run RUST_TEST_THREADS at a time, 4 unless the caller says
# otherwise: every test has a database of its own, and with a thread per core
# two runs at once use up the connections of one Postgres.
source "$(dirname "$0")/lib.sh"

usage="usage: just test [target] [--rust | --frontend] [--no-variants], or just test --smoke"
target=""
run_rust=true
run_frontend=true
check_variants=true
smoke_only=false
arguments=$#
while (($#)); do
    case "$1" in
        --rust) run_frontend=false ;;
        --frontend) run_rust=false check_variants=false ;;
        --no-variants) check_variants=false ;;
        --smoke) smoke_only=true ;;
        -*) die "unknown option '$1': $usage" ;;
        *)
            [[ -z "$target" ]] || die "only one target at a time: $usage"
            target="$1"
            ;;
    esac
    shift
done
if $smoke_only; then
    ((arguments == 1)) || die "--smoke goes alone: $usage"
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] || die "only skali itself has a smoke test"
    exec "$SKALI_DIR/scripts/smoke.sh"
fi
$run_rust || $run_frontend || die "--rust and --frontend exclude each other: $usage"

# Prints the page tests of tile <id>, as paths in frontend/ui. The panel app is
# skali's: a variant repo has none, and its own tiles have no page tests there.
tile_page_tests() {
    local ui="$REPO_DIR/frontend/ui"
    [[ -d "$ui/src" ]] || return 0
    # -z: an import may be broken over lines
    (cd "$ui" && grep -rlzE --include='*.test.*' --include='*.spec.*' \
        "(from|import)[[:space:]]*\(?[[:space:]]*[\"'](\.\./)+tiles/$1/frontend[/\"']" src || true) | sort
}

cargo_scope=(--workspace)
# In a variant repo skali's crates are workspace members too: Cargo makes a
# path dependency inside the workspace's folder one. Their tests are skali's,
# run by skali's CI, so a variant repo runs only those of its own crates.
if [[ "$REPO_DIR" != "$SKALI_DIR" ]]; then
    cargo_scope=()
    for crate in $(own_crates); do
        cargo_scope+=(-p "$crate")
    done
fi
frontend_scope=(--dir "$REPO_DIR" --recursive)
# The same for the frontend: the workspace has skali's packages too
# (workspace.sh), so a variant repo names its own, and with none runs no tests
if [[ "$REPO_DIR" != "$SKALI_DIR" ]]; then
    while IFS= read -r folder; do
        [[ ! -f "$folder/package.json" ]] || frontend_scope+=(--filter "./${folder#"$REPO_DIR"/}")
    done < <(frontend_folders)
    [[ " ${frontend_scope[*]} " == *" --filter "* ]] || frontend_scope=()
fi
page_tests=()
untested_pages="" # the tile whose pages were asked for and have no tests
if [[ -n "$target" ]]; then
    targets="$(test_targets)"
    grep -qx -- "$target" <<< "$targets" ||
        die "unknown target '$target'; valid targets: $(tr '\n' ' ' <<< "$targets")"
    check_variants=false
    if [[ -d "$REPO_DIR/tiles/$target" ]]; then
        if $run_frontend; then
            mapfile -t page_tests < <(tile_page_tests "$target")
            own="$REPO_DIR/tiles/$target/frontend/package.json"
            if ((!${#page_tests[@]})) && ! { [[ -f "$own" ]] && jq -e '.scripts.test' "$own" > /dev/null; }; then
                untested_pages="$target"
            fi
        fi
        cargo_scope=(-p "tile-$target")
        [[ -f "$REPO_DIR/tiles/$target/backend/Cargo.toml" ]] || cargo_scope=()
        frontend_scope=(--dir "$REPO_DIR/tiles/$target/frontend")
        [[ -f "$REPO_DIR/tiles/$target/frontend/package.json" ]] || run_frontend=false
    else
        cargo_scope=(-p "skali-$target")
        run_frontend=false
    fi
fi
((${#frontend_scope[@]})) || run_frontend=false

# In skali the demo has every tile, so that none escapes the variant checks
# (ADR 0025). First, because it takes no time and needs no database.
if $check_variants && [[ "$REPO_DIR" == "$SKALI_DIR" ]]; then
    in_demo="$(variant_tiles demo)"
    missing=""
    for manifest in "$REPO_DIR"/tiles/*/backend/Cargo.toml; do
        id="$(basename "$(dirname "$(dirname "$manifest")")")"
        grep -qx -- "$id" <<< "$in_demo" || missing+=" $id"
    done
    [[ -z "$missing" ]] || die "variants/demo.json must list every tile in tiles/; missing:$missing"

    # skali's tiles with text files have every language (ADR 0032); the type
    # check then finds a text that one file lacks
    for texts in "$REPO_DIR"/tiles/*/frontend/src/texts; do
        [[ -d "$texts" ]] || continue
        for language in en sv; do
            [[ -f "$texts/$language.ts" ]] ||
                die "${texts#"$REPO_DIR"/}/$language.ts is missing: skali's tiles have both languages"
        done
    done
fi

# The crates' tests and the variant checks need the database
if $run_rust; then
    SKALI_DATABASE_URL="$(database_url)"
    export SKALI_DATABASE_URL
    export RUST_TEST_THREADS="${RUST_TEST_THREADS:-4}"
    if [[ -f "$REPO_DIR/Cargo.toml" ]] && ((${#cargo_scope[@]})); then
        cargo test "${cargo_scope[@]}" "${SKALI_NO_DEP_DEBUG[@]}" --quiet
    fi
fi

if $run_frontend || ((${#page_tests[@]})); then
    frontend_install
fi
if $run_frontend; then
    pnpm "${frontend_scope[@]}" run --if-present test
fi
if ((${#page_tests[@]})); then
    pnpm --dir "$REPO_DIR/frontend/ui" exec vitest run "${page_tests[@]}"
fi

if ! $check_variants; then
    if [[ -z "$untested_pages" ]]; then
        echo "All selected tests passed."
    elif $run_rust && ((${#cargo_scope[@]})); then
        echo "No page tests were found for $untested_pages (its Rust tests passed)."
    else
        echo "No page tests were found for $untested_pages."
    fi
    exit 0
fi

# The full checks, on the test variant only (ADR 0029): built with the
# frontend, the program lists exactly its tiles, the page registry has exactly
# their pages, and the contract tests pass.
full_checks() { # full_checks <variant>
    local variant="$1" described expected actual with_pages registered
    "$SKALI_DIR/scripts/build.sh" "$variant" --quiet > /dev/null
    described="$("$REPO_DIR/target/variant/$variant/debug/skali" describe --json)"
    [[ "$(jq -r '.variant' <<< "$described")" == "$variant" ]] ||
        die "variant $variant: the program does not report its variant"
    expected="$(variant_tiles "$variant" | sort)"
    actual="$(jq -r '.modules[].id' <<< "$described" | sort)"
    [[ "$expected" == "$actual" ]] ||
        die "variant $variant: expected tiles [$(tr '\n' ' ' <<< "$expected")] but the program has [$(tr '\n' ' ' <<< "$actual")]"
    jq -e '[.modules[] | .migrations | type == "array" and all(.[]; has("version") and has("description") and (has("sql") | not))] | all' <<< "$described" > /dev/null ||
        die "variant $variant: every module must list migrations by version and description, without sql"
    jq -e '[.modules[] | select(.id == "hello") | .migrations | map([.version, .description])] | all(. == [[1, "create greeting"]])' <<< "$described" > /dev/null ||
        die "variant $variant: hello must list its migration 1, create greeting"
    # skali's own tiles only: a variant's tile may have one language
    if [[ "$REPO_DIR" == "$SKALI_DIR" ]]; then
        "$SKALI_DIR/scripts/tile-texts.sh" <<< "$described"
    fi
    with_pages="$(for id in $expected; do
        if [[ -d "$(find_tile "$id")/frontend" ]]; then echo "$id"; fi
    done)"
    registered="$(sed -n 's/^import { pages as pages_\([a-z0-9]*\) } .*/\1/p' "$REPO_DIR/.skali/pages/$variant.ts" | sort)"
    [[ "$with_pages" == "$registered" ]] ||
        die "variant $variant: expected the pages of [$(tr '\n' ' ' <<< "$with_pages")] but the registry has [$(tr '\n' ' ' <<< "$registered")]"
    echo "ok   variant $variant: $(tr '\n' ' ' <<< "$actual")"
    "$SKALI_DIR/scripts/contract-migrations.sh" "$variant"
    "$SKALI_DIR/scripts/contract-pages.sh" "$variant"
}

# Each variant's own, without a full build: its tile list, and its panel
# config, which must be there and fit its tiles
all="$(variants)"
for variant in $all; do
    program="$("$SKALI_DIR/scripts/listing-program.sh" "$variant")" ||
        die "variant $variant: its tiles do not build"
    config="$("$SKALI_DIR/scripts/panel-config.sh" "$variant" 2>&1)" || die "variant $variant: ${config#error: }"
    listed="$("$program" tiles --panel "$config" --json)" || die "variant $variant: its tile set is invalid"
    [[ "$(jq -r '.panel_config.state' <<< "$listed")" == ok ]] ||
        die "variant $variant: $config: $(jq -r '.panel_config.problems | join("; ")' <<< "$listed")"
    echo "ok   variant $variant: tile list and panel config"
done

# The test variant: in skali the demo, which has every tile; in a variant
# repo one generated with every tile of its variants and a panel config that
# lists them all
if [[ "$REPO_DIR" == "$SKALI_DIR" ]]; then
    full_checks demo
elif [[ -n "$all" ]]; then
    tiles="$(for variant in $all; do variant_tiles "$variant"; done | awk '!seen[$0]++')"
    mkdir -p "$SKALI_TEST_VARIANT_DIR"
    # Generated by skali from the variants of this repo; JSON has no comments
    jq -R -s '{tiles: split("\n") | map(select(. != ""))}' <<< "$tiles" > "$(variant_file "$SKALI_TEST_VARIANT")"
    program="$("$SKALI_DIR/scripts/listing-program.sh" "$SKALI_TEST_VARIANT")"
    "$program" panel-config > "$SKALI_TEST_VARIANT_DIR/panel-$SKALI_TEST_VARIANT.json"
    full_checks "$SKALI_TEST_VARIANT"
fi

# The chart and the browser smoke test, only in skali and only on a full run
if [[ "$REPO_DIR" == "$SKALI_DIR" ]] && $run_rust && $run_frontend; then
    "$SKALI_DIR/scripts/chart-test.sh"
    "$SKALI_DIR/scripts/smoke.sh"
fi

echo "All tests passed."
