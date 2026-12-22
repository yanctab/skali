#!/usr/bin/env bash
# Fast check of one file, run after every edit by coding agents.
#
#   lint-file.sh <path>
source "$(dirname "$0")/lib.sh"

file="${1:-}"
[[ -n "$file" ]] || die "usage: just lint-file <path>"
[[ -f "$file" ]] || exit 0

case "$file" in
    *.rs) rustfmt --check --edition 2021 "$file" ;;
    *.ts | *.tsx)
        # Installed only when missing: this runs after every edit
        [[ -x "$SKALI_LINT_DIR/node_modules/.bin/eslint" ]] || frontend_install
        frontend_prettier --log-level warn --check "$file"
        frontend_eslint --no-warn-ignored "$file"
        ;;
    *.sh) bash -n "$file" ;;
    *.json) jq . "$file" > /dev/null ;;
esac
