#!/usr/bin/env bash
# Builds a variant, brings up the local database, migrates it and serves:
# the program, and next to it the frontend dev server with hot reload.
#
#   dev.sh [variant]     (default: the repo's only variant)
#
# Without a variant the panel config is panel-skali.json.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
panel_flags=()
if [[ -z "$variant" ]]; then
    panel_flags=(--default-panel)
    all="$(variants)"
    if [[ "$(wc -l <<< "$all")" -eq 1 && -n "$all" ]]; then
        variant="$all"
    else
        die "usage: just dev <variant>   (variants: $(tr '\n' ' ' <<< "$all"))"
    fi
fi

"$SKALI_DIR/scripts/build.sh" "$variant" "${panel_flags[@]}" --panel-note
"$SKALI_DIR/scripts/db.sh" up
export SKALI_DATABASE_URL="${SKALI_DATABASE_URL:-$SKALI_DB_LOCAL_URL}"
export SKALI_PUBLIC_URL="${SKALI_PUBLIC_URL:-$SKALI_DEV_URL}"
export SKALI_ENVIRONMENT="${SKALI_ENVIRONMENT:-development}"
skali="$REPO_DIR/target/variant/$variant/debug/skali"
"$skali" migrate
frontend_install

"$skali" serve &
backend=$!
(cd "$SKALI_DIR/frontend/ui" && SKALI_PAGES="$REPO_DIR/.skali/pages/$variant.ts" exec node_modules/.bin/vite) &
frontend=$!

# Neither is left running: when one stops, or on Ctrl-C, both are stopped
trap 'kill "$backend" "$frontend" 2> /dev/null || true; wait' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
wait -n
