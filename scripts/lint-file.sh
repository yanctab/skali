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
    *.sh) bash -n "$file" ;;
    *.json) jq . "$file" > /dev/null ;;
esac
