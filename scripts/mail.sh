#!/usr/bin/env bash
# mail.sh <variant> <args...>: runs `skali mail <args...>` for a variant
# against the local database.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: just mail <variant> <args...>, e.g. test --to <address> --as <email>"
shift
"$SKALI_DIR/scripts/build.sh" "$variant" --program-only --quiet > /dev/null
if [[ -n "${SKALI_DATABASE_URL:-}" ]]; then
    echo "just mail: using the database in SKALI_DATABASE_URL" >&2
else
    echo "just mail: using the local database" >&2
fi
export SKALI_DATABASE_URL="${SKALI_DATABASE_URL:-$SKALI_DB_LOCAL_URL}"
exec "$REPO_DIR/target/variant/$variant/debug/skali" mail "$@"
