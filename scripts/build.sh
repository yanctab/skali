#!/usr/bin/env bash
# Builds the skali program for one variant.
#
#   build.sh <variant> [--release]
#
# The program ends up at target/variant/<variant>/{debug,release}/skali.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: just build <variant> [--release]   (variants: $(variants | tr '\n' ' '))"
shift

app="$("$SKALI_DIR/scripts/variant-app.sh" "$variant")"
cargo build --manifest-path "$app/Cargo.toml" --target-dir "$REPO_DIR/target/variant/$variant" "$@"

profile=debug
[[ " $* " == *" --release "* ]] && profile=release
echo "built: target/variant/$variant/$profile/skali"
