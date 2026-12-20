#!/usr/bin/env bash
# Builds a variant and serves it locally.
#
#   dev.sh [variant]     (default: the repo's only variant, or demo)
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
if [[ -z "$variant" ]]; then
    all="$(variants)"
    if [[ "$(wc -l <<< "$all")" -eq 1 && -n "$all" ]]; then
        variant="$all"
    else
        die "usage: just dev <variant>   (variants: $(tr '\n' ' ' <<< "$all"))"
    fi
fi

"$SKALI_DIR/scripts/build.sh" "$variant"
exec "$REPO_DIR/target/variant/$variant/debug/skali" serve
