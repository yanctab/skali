#!/usr/bin/env bash
# Formats the code of the repo, so that the format check in lint passes.
source "$(dirname "$0")/lib.sh"

if [[ -f "$REPO_DIR/Cargo.toml" ]]; then
    cargo fmt --all
fi

echo "Formatted."
