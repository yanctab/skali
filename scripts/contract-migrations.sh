#!/usr/bin/env bash
# contract-migrations.sh <variant>: the migrations-apply contract test.
#
# On a throwaway database next to the one at SKALI_DATABASE_URL, the built
# variant program must migrate, then apply nothing the second time, and every
# object a tile created must live in the tile's own schema, and every
# foreign key of a tile's tables must point to the tile's own schema or to
# skali. The database is dropped when the script ends, also on failure.
source "$(dirname "$0")/lib.sh"

variant="${1:?usage: contract-migrations.sh <variant>}"
program="$REPO_DIR/target/variant/$variant/debug/skali"
admin_url="$(database_url)"
command -v psql > /dev/null 2>&1 || die "psql is not installed; run 'just setup'"

# The throwaway database lives on the same server, under a unique name
database="skali_contract_$$_$RANDOM"
base="${admin_url%%\?*}"
query=""
[[ "$admin_url" == *\?* ]] && query="?${admin_url#*\?}"
url="${base%/*}/$database$query"

psql_admin() { psql -X -q -v ON_ERROR_STOP=1 "$admin_url" "$@"; }
psql_db() { psql -X -q -At -F $'\t' -v ON_ERROR_STOP=1 "$url" "$@"; }

drop_database() {
    psql_admin -c "DROP DATABASE IF EXISTS \"$database\" WITH (FORCE)" > /dev/null 2>&1 || true
}
trap drop_database EXIT

psql_admin -c "CREATE DATABASE \"$database\"" > /dev/null ||
    die "variant $variant: could not create the throwaway database $database"

migrate() { SKALI_DATABASE_URL="$url" "$program" migrate 2>&1; }

output="$(migrate)" ||
    die "variant $variant: migrate failed on a fresh database:
$output"

users="$(psql_db -c "SELECT count(*) FROM skali.users")"
[[ "$users" == 0 ]] ||
    die "variant $variant: a freshly migrated database has $users user(s); there must be no default login"

history_rows() { psql_db -c "SELECT count(*) FROM skali.migration_history"; }
before="$(history_rows)"
output="$(migrate)" ||
    die "variant $variant: the second migrate failed:
$output"
after="$(history_rows)"
[[ "$before" == "$after" ]] ||
    die "variant $variant: the second migrate applied $((after - before)) migration(s); it must apply nothing"

tiles="$("$program" describe --json | jq -r '.modules[].id' | paste -sd, -)"

# Each object is attributed to the migration that created it: the object and
# the history row of its migration were written by the same transaction.
outside="$(psql_db -v tiles="{$tiles}" <<'SQL'
WITH objects AS (
    SELECT c.xmin::text AS tx, n.nspname AS schema, c.relname AS name,
           CASE c.relkind WHEN 'v' THEN 'view' WHEN 'm' THEN 'materialized view'
                          WHEN 'S' THEN 'sequence' WHEN 'c' THEN 'type'
                          ELSE 'table' END AS kind
      FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
     WHERE c.relkind IN ('r', 'p', 'v', 'm', 'S', 'f', 'c')
    UNION ALL
    SELECT t.xmin::text, n.nspname, t.typname, 'type'
      FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace
     WHERE t.typrelid = 0 AND t.typcategory <> 'A'
    UNION ALL
    SELECT p.xmin::text, n.nspname, p.proname, 'function'
      FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
)
SELECT coalesce(h.module, 'unknown'), o.kind, o.schema || '.' || o.name
  FROM objects o
  LEFT JOIN skali.migration_history h ON h.xmin::text = o.tx
 WHERE o.schema NOT LIKE 'pg\_%' AND o.schema <> 'information_schema'
   AND (h.module IS NULL AND o.schema <> ALL (:'tiles'::text[] || 'skali'::text)
        OR h.module IS NOT NULL AND o.schema <> h.module)
 ORDER BY 1, 3;
SQL
)"
if [[ -n "$outside" ]]; then
    while IFS=$'\t' read -r tile kind object; do
        echo "variant $variant: tile $tile: $kind $object is outside the tile's own schema" >&2
    done <<< "$outside"
    exit 1
fi

foreign="$(psql_db -v tiles="{$tiles}" <<'SQL'
SELECT rn.nspname, con.conname, rn.nspname || '.' || rc.relname, fn.nspname || '.' || fc.relname
  FROM pg_constraint con
  JOIN pg_class rc ON rc.oid = con.conrelid JOIN pg_namespace rn ON rn.oid = rc.relnamespace
  JOIN pg_class fc ON fc.oid = con.confrelid JOIN pg_namespace fn ON fn.oid = fc.relnamespace
 WHERE con.contype = 'f' AND rn.nspname = ANY (:'tiles'::text[])
   AND fn.nspname NOT IN (rn.nspname, 'skali')
 ORDER BY 1, 3, 2;
SQL
)"
if [[ -n "$foreign" ]]; then
    while IFS=$'\t' read -r tile constraint table target; do
        echo "variant $variant: tile $tile: foreign key $constraint on $table points to $target, which is neither the tile's own schema nor skali" >&2
    done <<< "$foreign"
    exit 1
fi

echo "ok   variant $variant: migrations apply, once, within the tiles' own schemas"
