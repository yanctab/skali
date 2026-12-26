#!/usr/bin/env bash
# mail.sh <variant> <args...>: runs `skali mail <args...>` for a variant
# against the local database.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: just mail <variant> <args...>, e.g. test --to <address> --as <email>"
shift
"$SKALI_DIR/scripts/build.sh" "$variant" --program-only --quiet > /dev/null
export SKALI_DATABASE_URL="${SKALI_DATABASE_URL:-$SKALI_DB_LOCAL_URL}"
exec "$REPO_DIR/target/variant/$variant/debug/skali" mail "$@"
