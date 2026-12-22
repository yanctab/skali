#!/usr/bin/env bash
# Runs the tests: the crates' own tests, then every variant of the repo is
# built and asked to describe itself, which must list exactly its tiles.
source "$(dirname "$0")/lib.sh"

SKALI_DATABASE_URL="$(database_url)"
export SKALI_DATABASE_URL

if [[ -f "$REPO_DIR/Cargo.toml" ]]; then
    cargo test --workspace --quiet
fi

frontend_install
pnpm --dir "$REPO_DIR" --recursive --silent run test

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

# skali also tests its own recipes from the outside, as a variant repo uses them
if [[ "$REPO_DIR" == "$SKALI_DIR" && -x "$SKALI_DIR/scripts/selftest.sh" ]]; then
    "$SKALI_DIR/scripts/selftest.sh"
fi

echo "All tests passed."
