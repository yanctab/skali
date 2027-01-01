#!/usr/bin/env bash
# Formats the code of the repo, so that the format check in lint passes. Of a
# variant repo that is its own code: nothing under skali/ is changed.
source "$(dirname "$0")/lib.sh"

if [[ -f "$REPO_DIR/Cargo.toml" ]]; then
    fmt_scope=(--all)
    if [[ "$REPO_DIR" != "$SKALI_DIR" ]]; then
        fmt_scope=()
        for crate in $(own_crates); do
            fmt_scope+=(-p "$crate")
        done
    fi
    # Empty in a variant repo with no crates of its own
    if ((${#fmt_scope[@]})); then
        cargo fmt "${fmt_scope[@]}"
    fi
fi

mapfile -t frontend < <(frontend_folders)
if ((${#frontend[@]})); then
    frontend_install
    cd "$REPO_DIR"
    frontend_prettier --log-level warn --write "${frontend[@]}"
    # The list of pages with written-in text is shortened, never made. What
    # else ESLint finds (exit 1) is for lint to say.
    if [[ -f eslint-suppressions.json ]]; then
        frontend_eslint --no-error-on-unmatched-pattern --prune-suppressions "${frontend[@]}" \
            > /dev/null || [[ $? == 1 ]]
        if jq -e '. == {}' eslint-suppressions.json > /dev/null; then
            rm eslint-suppressions.json
        fi
    fi
fi

echo "Formatted."
