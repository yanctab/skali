#!/usr/bin/env bash
# Runs the tests: the crates' own tests, the frontend's, then every variant of
# the repo is built and asked to describe itself, which must list exactly its
# tiles.
#
#   test.sh [target]
#
# A target (a tile or a crate) runs only its tests, and no variant checks.
source "$(dirname "$0")/lib.sh"

target=""
while (($#)); do
    case "$1" in
        -*) die "unknown option '$1': usage: just test [target]" ;;
        *)
            [[ -z "$target" ]] || die "only one target at a time: usage: just test [target]"
            target="$1"
            ;;
    esac
    shift
done

cargo_scope=(--workspace)
if [[ -n "$target" ]]; then
    targets="$(test_targets)"
    grep -qx -- "$target" <<< "$targets" ||
        die "unknown target '$target'; valid targets: $(tr '\n' ' ' <<< "$targets")"
    tile="$REPO_DIR/tiles/$target"
    if [[ -d "$tile" ]]; then
        cargo_scope=(-p "tile-$target")
        frontend="$tile/frontend"
        [[ -f "$tile/backend/Cargo.toml" ]] || cargo_scope=()
    else
        cargo_scope=(-p "skali-$target")
        frontend=""
    fi
fi

if [[ -f "$REPO_DIR/Cargo.toml" ]] && ((${#cargo_scope[@]})); then
    SKALI_DATABASE_URL="$(database_url)"
    export SKALI_DATABASE_URL
    cargo test "${cargo_scope[@]}" --quiet
fi

if [[ -n "$target" ]]; then
    if [[ -f "$frontend/package.json" ]]; then
        frontend_install
        pnpm --dir "$frontend" run test
    fi
    echo "All tests of $target passed."
    exit 0
fi

frontend_install
pnpm --dir "$REPO_DIR" --recursive run test

# The variant checks need the database even without a Cargo.toml of the repo's own
SKALI_DATABASE_URL="$(database_url)"
export SKALI_DATABASE_URL

for variant in $(variants); do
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
    echo "ok   variant $variant: $(tr '\n' ' ' <<< "$actual")"
    "$SKALI_DIR/scripts/contract-migrations.sh" "$variant"
done

echo "All tests passed."
