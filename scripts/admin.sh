#!/usr/bin/env bash
# admin.sh create <variant> <email> [flags]: runs `skali admin create` for a
# variant against the local database and prints the one-time setup link.
# admin.sh run <variant> <args...>: runs `skali admin <args...>` for a variant
# against the local database.
source "$(dirname "$0")/lib.sh"

action="${1:-}"
case "$action" in
    create)
        variant="${2:-}"
        email="${3:-}"
        [[ -n "$variant" && -n "$email" ]] ||
            die "usage: just admin-create <variant> <email> [--name <name>]"
        shift 3
        "$SKALI_DIR/scripts/build.sh" "$variant" --program-only --quiet > /dev/null
        export SKALI_DATABASE_URL="${SKALI_DATABASE_URL:-$SKALI_DB_LOCAL_URL}"
        export SKALI_PUBLIC_URL="${SKALI_PUBLIC_URL:-$SKALI_DEV_URL}"
        exec "$REPO_DIR/target/variant/$variant/debug/skali" admin create --email "$email" "$@"
        ;;
    run)
        variant="${2:-}"
        [[ -n "$variant" ]] || die "usage: just admin <variant> <args...>, e.g. audit --as <email>"
        shift 2
        "$SKALI_DIR/scripts/build.sh" "$variant" --program-only --quiet > /dev/null
        export SKALI_DATABASE_URL="${SKALI_DATABASE_URL:-$SKALI_DB_LOCAL_URL}"
        export SKALI_PUBLIC_URL="${SKALI_PUBLIC_URL:-$SKALI_DEV_URL}"
        exec "$REPO_DIR/target/variant/$variant/debug/skali" admin "$@"
        ;;
    *)
        die "usage: admin.sh create|run <variant> ..."
        ;;
esac
