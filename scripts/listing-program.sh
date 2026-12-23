#!/usr/bin/env bash
# Builds the program that lists a variant's tiles, without a panel config and
# without the frontend, and prints its path. It is target/variant/<variant>/
# debug/skali-list, next to the variant's own program and apart from it.
#
#   listing-program.sh <variant>
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: listing-program.sh <variant>"

app="$("$SKALI_DIR/scripts/variant-app.sh" "$variant" --listing)"
cargo build --quiet --manifest-path "$app/Cargo.toml" --target-dir "$REPO_DIR/target/variant/$variant" >&2
echo "$REPO_DIR/target/variant/$variant/debug/skali-list"
