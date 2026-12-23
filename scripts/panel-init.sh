#!/usr/bin/env bash
# Writes a first panel config, panel-<variant>.json in the justfile's folder:
# every tile of the build in declaration order, and a placeholder name. An
# existing file is never changed.
#
#   panel-init.sh <variant>
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: just panel-init <variant>   (variants: $(variants | tr '\n' ' '))"

name="panel-$variant.json"
file="$REPO_DIR/$name"

exists() { [[ -e "$1" || -L "$1" ]]; }

# Before the build, which takes a while
! exists "$file" || die "$file already exists; it is left as it is"
# A build invoked from there would take that one instead of a new one here
! exists "$INVOCATION_DIR/$name" ||
    die "$INVOCATION_DIR/$name already exists, and a build invoked there takes it before one in $REPO_DIR"

program="$("$SKALI_DIR/scripts/listing-program.sh" "$variant")"

# Written aside and moved into place, so that there is never half a file
draft="$file.draft.$$"
trap 'rm -f "$draft"' EXIT
"$program" panel-config > "$draft"
mv -n "$draft" "$file"
! exists "$draft" || die "$file already exists; it is left as it is"
echo "written: $file"
echo "next: give the panel its name and arrange the tiles (see \"The panel config\" in skali's README)"
