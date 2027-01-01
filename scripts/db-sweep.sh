#!/usr/bin/env bash
# db-sweep.sh: drops the test databases that test runs left behind, which are
# those whose process is gone. A test database is named
# skali_test_<pid>_<counter>_<nanos> (backend/crates/server/src/testdb.rs).
# The pid says something only about the runs whose process this machine's /proc
# shows. A run in another pid namespace (a container, a sandbox of its own) or on
# another machine looks dead, so a database is dropped only when it is also
# older than an hour, by the time in its name, and has no connection. It is
# dropped without FORCE: a connection that comes in between makes the drop fail,
# and the database counts as kept. Still unseen: a run that holds a database
# for more than an hour without any connection to it.
source "$(dirname "$0")/lib.sh"

nothing="no database reachable, nothing to sweep"
if [[ -z "${SKALI_DATABASE_URL:-}" ]] && ! local_db_running; then
    echo "$nothing: set SKALI_DATABASE_URL, or start the local Postgres with 'just up'"
    exit 0
fi
require psql
url="$(database_url)"
run_sql() { psql -X -q -At -v ON_ERROR_STOP=1 "$url" -c "$1"; }

# psql exits with 2 when it cannot connect, and says why
status=0
names="$(run_sql 'SELECT d.datname, (SELECT count(*) FROM pg_stat_activity a WHERE a.datname = d.datname) FROM pg_database d')" || status=$?
if [[ $status -eq 2 ]]; then
    echo "$nothing"
    exit 0
fi
[[ $status -eq 0 ]] || exit "$status"
hour=$((3600 * 1000000000))
now="$(date +%s%N)"
dropped=0 kept=0
while IFS='|' read -r name connections; do
    [[ "$name" =~ ^skali_test_([0-9]+)_[0-9]+_([0-9]+)$ ]] || continue
    pid="${BASH_REMATCH[1]}" made="${BASH_REMATCH[2]}"
    # not `kill -0`, which also fails for another user's process
    if [[ -e "/proc/$pid" ]] || ((now - made < hour)) || [[ "${connections:-0}" != 0 ]]; then
        kept=$((kept + 1))
    elif run_sql "DROP DATABASE IF EXISTS \"$name\""; then
        dropped=$((dropped + 1))
    else
        kept=$((kept + 1))
    fi
done <<< "$names"
echo "test databases: dropped $dropped, kept $kept"
