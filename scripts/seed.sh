#!/usr/bin/env bash
# seed.sh <variant>: loads the example users into the local development
# database with `skali seed`. The program refuses unless SKALI_ENVIRONMENT
# is development; it is development here unless the caller says otherwise.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" ]] || die "usage: just seed <variant>"
"$SKALI_DIR/scripts/build.sh" "$variant" --program-only --quiet > /dev/null
export SKALI_DATABASE_URL="${SKALI_DATABASE_URL:-$SKALI_DB_LOCAL_URL}"
export SKALI_ENVIRONMENT="${SKALI_ENVIRONMENT:-development}"
exec "$REPO_DIR/target/variant/$variant/debug/skali" seed
