#!/usr/bin/env bash
# Builds the skali program and the frontend for one variant.
#
#   build.sh <variant> [--default-panel] [--panel-note] [--release]
#
# --panel-note ends by naming, on stderr, the tiles of the build that the
# panel config does not list; `just build` and `just dev` give it.
#
# The program ends up at target/variant/<variant>/{debug,release}/skali, the
# frontend's static files at target/variant/<variant>/frontend. It is compiled
# in the checkout's target/, see variant_cargo_build in lib.sh.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: just build <variant> [--release]   (variants: $(variants | tr '\n' ' '))"
shift

# Set by dev.sh when it was given no variant: build with panel-skali.json
panel_flags=()
if [[ "${1:-}" == --default-panel ]]; then
    panel_flags=(--default-panel)
    shift
fi
panel_note=false
if [[ "${1:-}" == --panel-note ]]; then
    panel_note=true
    shift
fi

app="$("$SKALI_DIR/scripts/variant-app.sh" "$variant" "${panel_flags[@]}")"
variant_cargo_build "$app" "$variant" skali "$@"

profile=debug
[[ " $* " == *" --release "* ]] && profile=release
echo "built: target/variant/$variant/$profile/skali"

pages="$("$SKALI_DIR/scripts/variant-pages.sh" "$variant" "$REPO_DIR/target/variant/$variant/$profile/skali")"

frontend_install
vite_flags=()
[[ " $* " == *" --quiet "* ]] && vite_flags=(--logLevel warn)
(
    cd "$SKALI_DIR/frontend/ui"
    # to stderr: tsc reports type errors on stdout, which callers discard
    node_modules/.bin/tsc --noEmit >&2
    SKALI_PAGES="$pages" node_modules/.bin/vite build --outDir "$REPO_DIR/target/variant/$variant/frontend" --emptyOutDir "${vite_flags[@]}"
)
echo "built: target/variant/$variant/frontend"

if $panel_note; then
    "$REPO_DIR/target/variant/$variant/$profile/skali" panel-note
fi
