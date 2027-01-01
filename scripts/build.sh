#!/usr/bin/env bash
# Builds the skali program and the frontend for one variant.
#
#   build.sh <variant> [--default-panel] [--panel-note] [--program-only] [cargo flags]
#
# --panel-note ends by naming, on stderr, the tiles of the build that the
# panel config does not list; `just build` and `just dev` give it.
# --program-only builds the program and no frontend, for the recipes that
# only run it (describe, admin, run, seed, tick).
# Other flags, such as --release, go to cargo.
#
# The program ends up at target/variant/<variant>/{debug,release}/skali, the
# frontend's static files at target/variant/<variant>/frontend. It is compiled
# in the checkout's target/, see variant_cargo_build in lib.sh.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: just build <variant> [--release]   (variants: $(variants | tr '\n' ' '))"
shift

# --default-panel is set by dev.sh when it was given no variant and
# panel-skali.json exists: build with panel-skali.json
panel_flags=()
panel_note=false
program_only=false
cargo_flags=()
for flag in "$@"; do
    case "$flag" in
        --default-panel) panel_flags=(--default-panel) ;;
        --panel-note) panel_note=true ;;
        --program-only) program_only=true ;;
        *) cargo_flags+=("$flag") ;;
    esac
done
set -- "${cargo_flags[@]}"

app="$("$SKALI_DIR/scripts/variant-app.sh" "$variant" "${panel_flags[@]}")"
variant_cargo_build "$app" "$variant" skali "$@"

profile=debug
[[ " $* " == *" --release "* ]] && profile=release
# The program refuses a set of tiles that does not fit together, such as one
# that lacks a module another needs (ADR 0036 §3), and a bad panel config
check="$("$REPO_DIR/target/variant/$variant/$profile/skali" --version 2>&1)" || {
    echo "$check" >&2
    exit 1
}
echo "built: target/variant/$variant/$profile/skali"
$program_only && exit 0

pages="$("$SKALI_DIR/scripts/variant-pages.sh" "$variant" "$REPO_DIR/target/variant/$variant/$profile/skali")"

frontend_install
vite_flags=()
[[ " $* " == *" --quiet "* ]] && vite_flags=(--logLevel warn)
(
    cd "$SKALI_DIR/frontend/ui"
    # to stderr: tsc reports type errors on stdout, which callers discard
    node_modules/.bin/tsc --noEmit >&2
    # the app knows the tiles' pages as a declared module only, so each tile
    # of the variant is checked by itself
    for id in $(build_tiles "$variant"); do
        for project in "$(find_tile "$id")"/frontend/tsconfig*.json; do
            [[ ! -f "$project" ]] || "$SKALI_LINT_DIR/node_modules/.bin/tsc" --noEmit -p "$project" >&2
        done
    done
    SKALI_PAGES="$pages" node_modules/.bin/vite build --outDir "$REPO_DIR/target/variant/$variant/frontend" --emptyOutDir "${vite_flags[@]}"
)
echo "built: target/variant/$variant/frontend"

if $panel_note; then
    "$REPO_DIR/target/variant/$variant/$profile/skali" panel-note
fi
