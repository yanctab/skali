#!/usr/bin/env bash
# Lists the tiles of a variant, also when its panel config is missing or does
# not fit the build. Only the listing goes to stdout.
#
#   tiles.sh <variant> [--json]
source "$(dirname "$0")/lib.sh"

usage="usage: just tiles <variant> [--json]"
variant="${1:-}"
[[ -n "$variant" ]] || die "$usage   (variants: $(variants | tr '\n' ' '))"
shift
[[ $# -eq 0 || "$*" == --json ]] || die "$usage"

program="$("$SKALI_DIR/scripts/listing-program.sh" "$variant")"

# The only way the lookup fails is that there is no file
if found="$("$SKALI_DIR/scripts/panel-config.sh" "$variant" 2>&1)"; then
    exec "$program" tiles --panel "$found" "$@"
fi
exec "$program" tiles --missing "${found#error: }" "$@"
