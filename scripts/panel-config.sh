#!/usr/bin/env bash
# Prints the panel config of a build: panel-<variant>.json, or
# panel-skali.json when no variant is given. It is looked for in the folder
# just was invoked from, then in the justfile's folder; the first match wins.
#
#   panel-config.sh [variant]
source "$(dirname "$0")/lib.sh"

name="panel-${1:-skali}.json"
# The generated test variant's is next to its tile list (ADR 0029)
if [[ "${1:-}" == "$SKALI_TEST_VARIANT" && "$REPO_DIR" != "$SKALI_DIR" ]]; then
    echo "$SKALI_TEST_VARIANT_DIR/$name"
    exit 0
fi
for folder in "$INVOCATION_DIR" "$REPO_DIR"; do
    if [[ -f "$folder/$name" ]]; then
        echo "$folder/$name"
        exit 0
    fi
done
die "no panel config: $name is neither in $INVOCATION_DIR (where just was invoked) nor in $REPO_DIR (the justfile's directory)"
