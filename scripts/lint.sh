#!/usr/bin/env bash
# Format check and static analysis for the whole repo.
source "$(dirname "$0")/lib.sh"

if [[ -f "$REPO_DIR/Cargo.toml" ]]; then
    cargo fmt --all --check || die "the code is not formatted: run 'just fmt'"
    cargo clippy --workspace --all-targets --quiet -- -D warnings
fi

while IFS= read -r script; do
    bash -n "$script"
done < <(find "$REPO_DIR/scripts" -name '*.sh' -type f 2> /dev/null | sort)

if [[ -x "$REPO_DIR/scripts/boundary-check.sh" ]]; then
    "$REPO_DIR/scripts/boundary-check.sh"
fi

echo "Lint passed."
