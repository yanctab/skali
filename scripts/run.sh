#!/usr/bin/env bash
# run.sh <variant> <args...>: runs `skali <args...>` for a variant against the
# local database, from the folder `just` was invoked from, so that a relative
# path in the arguments means the caller's folder.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: just run <variant> <args...>, e.g. calendar source list --as <email>"
shift
"$SKALI_DIR/scripts/build.sh" "$variant" --program-only --quiet > /dev/null
export SKALI_DATABASE_URL="${SKALI_DATABASE_URL:-$SKALI_DB_LOCAL_URL}"
export SKALI_PUBLIC_URL="${SKALI_PUBLIC_URL:-$SKALI_DEV_URL}"
cd "$INVOCATION_DIR"
exec "$REPO_DIR/target/variant/$variant/debug/skali" "$@"
