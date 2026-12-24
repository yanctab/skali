#!/usr/bin/env bash
# Removes this checkout's build output, all of target/ and nothing else.
source "$(dirname "$0")/lib.sh"

rm -rf "$REPO_DIR/target"
