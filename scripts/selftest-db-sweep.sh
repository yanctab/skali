#!/usr/bin/env bash
# Tests `just db-sweep` with a copy of skali in a temporary repo. psql and
# docker are stand-ins (system boundaries), so the machine's own Docker and
# database are never touched. Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
live=""
trap '[[ -z "$live" ]] || kill "$live"; rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR SKALI_DATABASE_URL
failed=0

check() { # check <name> <command...>
    local name="$1"
    shift
    if "$@" > "$tmp/output" 2>&1; then
        echo "ok   selftest: $name"
    else
        echo "FAIL selftest: $name"
        sed 's/^/     /' "$tmp/output"
        failed=$((failed + 1))
    fi
}

repo="$tmp/repo" state="$tmp/state"
mkdir -p "$repo" "$tmp/bin"
cp -r "$skali/scripts" "$skali/skali.just" "$repo/"
printf "import 'skali.just'\n" > "$repo/justfile"

# The local container runs while $STATE/running exists
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
[[ "$1" == ps && -e "$STATE/running" ]] && echo abc123
exit 0
STUB
# The server has the databases listed in $STATE/databases, one name a line. A
# DROP takes the name out and is noted in $STATE/dropped
cat > "$tmp/bin/psql" << 'STUB'
#!/usr/bin/env bash
sql="${*: -1}"
[[ ! -e "$STATE/unreachable" ]] || {
    echo 'psql: error: connection to server at "localhost" failed: Connection refused' >&2
    exit 2
}
case "$sql" in
    # with the number of connections when asked for it; $STATE/connected lists
    # the databases that have one
    *pg_stat_activity*)
        while IFS= read -r name; do
            echo "$name|$(grep -cxF -- "$name" "$STATE/connected" || true)"
        done < "$STATE/databases"
        ;;
    SELECT*) cat "$STATE/databases" ;;
    "DROP DATABASE "*)
        name="${sql#*\"}"
        name="${name%%\"*}"
        echo "$sql" >> "$STATE/statements"
        # a database in $STATE/busy gets a connection before the drop
        if grep -qxF -- "$name" "$STATE/busy"; then
            echo "ERROR:  database \"$name\" is being accessed by other users" >&2
            exit 1
        fi
        echo "$name" >> "$STATE/dropped"
        ;;
esac
STUB
chmod +x "$tmp/bin"/*

# a process that runs during the tests, and pids that no process can have
sleep 600 &
live=$!
dead=99999999 dead_too=99999998

fresh() { # fresh <database...>: the local Postgres runs and has these
    rm -rf "$state"
    mkdir -p "$state"
    touch "$state/running"
    : > "$state/dropped"
    : > "$state/databases"
    : > "$state/connected"
    : > "$state/busy"
    : > "$state/statements"
    [[ $# -eq 0 ]] || printf '%s\n' "$@" > "$state/databases"
}

sweep() { # in the temporary repo, among the stand-ins
    env -C "$repo" STATE="$state" PATH="$tmp/bin:$PATH" just db-sweep
}

dropped() { # dropped <name...>: exactly these were dropped
    diff <([[ $# -eq 0 ]] || printf '%s\n' "$@") "$state/dropped"
}

drops_only_the_dead() {
    # pid 1 runs and is not ours
    fresh "skali_test_${dead}_0_1" "skali_test_${live}_0_2" "skali_test_1_0_3" "skali_test_${dead_too}_4_5"
    sweep && dropped "skali_test_${dead}_0_1" "skali_test_${dead_too}_4_5"
}
check "db-sweep drops the test databases of dead processes and keeps those of live ones" drops_only_the_dead

# prints <line...>: the sweep succeeds and says exactly this
prints() {
    local out
    out="$(sweep 2>&1)" || { echo "$out"; return 1; }
    diff <(printf '%s\n' "$@") <(echo "$out")
}

reports_the_counts() {
    fresh "skali_test_${dead}_0_1" "skali_test_${live}_0_2" "skali_test_${dead_too}_4_5"
    prints "test databases: dropped 2, kept 1" || return 1
    fresh
    prints "test databases: dropped 0, kept 0"
}
check "db-sweep says how many test databases it dropped and kept" reports_the_counts

leaves_other_databases() {
    # the last three look much like test databases, and one is of no run
    fresh postgres skali skali_second "skali_test_${dead}_0_1" "skali_smoke_${dead}_0_1" \
        "my_skali_test_${dead}_0_1" "skali_test_${dead}_0_1_copy" skali_test_by_hand
    sweep && dropped "skali_test_${dead}_0_1"
}
check "db-sweep never touches a database that is not a test database" leaves_other_databases

# The guard: a run the sweep cannot see (another pid namespace, another
# machine) looks dead, so a database is dropped only when it is also an hour old
# and has no connection, and without FORCE
now="$(date +%s%N)"
old=1

keeps_a_young_one() {
    # 59 minutes old, and 61
    fresh "skali_test_${dead}_0_$((now - 59 * 60 * 1000000000))" "skali_test_${dead}_1_$((now - 61 * 60 * 1000000000))"
    sweep && dropped "skali_test_${dead}_1_$((now - 61 * 60 * 1000000000))"
}
check "db-sweep keeps a test database younger than an hour, also of a dead pid" keeps_a_young_one

keeps_a_connected_one() {
    fresh "skali_test_${dead}_0_$old" "skali_test_${dead_too}_0_$old"
    echo "skali_test_${dead}_0_$old" > "$state/connected"
    prints "test databases: dropped 1, kept 1" && dropped "skali_test_${dead_too}_0_$old"
}
check "db-sweep keeps a test database that has a connection, also of a dead pid" keeps_a_connected_one

drops_without_force() {
    fresh "skali_test_${dead}_0_$old"
    sweep && dropped "skali_test_${dead}_0_$old" && ! grep -qi force "$state/statements"
}
check "db-sweep drops without FORCE, so it never cuts off a connection" drops_without_force

counts_a_failed_drop_as_kept() {
    fresh "skali_test_${dead}_0_$old" "skali_test_${dead_too}_0_$old"
    echo "skali_test_${dead}_0_$old" > "$state/busy"
    sweep > "$tmp/out" 2>&1 || { cat "$tmp/out"; return 1; }
    tail -n 1 "$tmp/out" | grep -qxF "test databases: dropped 1, kept 1" && dropped "skali_test_${dead_too}_0_$old"
}
check "db-sweep counts a test database it could not drop as kept, and succeeds" counts_a_failed_drop_as_kept

url=postgres://ann@db.club.example/skali

without_a_database() {
    fresh "skali_test_${dead}_0_1"
    rm "$state/running"
    prints "no database reachable, nothing to sweep: set SKALI_DATABASE_URL, or start the local Postgres with 'just up'" &&
        dropped || return 1
    fresh "skali_test_${dead}_0_1"
    touch "$state/unreachable"
    SKALI_DATABASE_URL=$url prints \
        'psql: error: connection to server at "localhost" failed: Connection refused' \
        "no database reachable, nothing to sweep" && dropped
}
check "db-sweep with no database reachable says so and succeeds" without_a_database

if [[ $failed -ne 0 ]]; then
    echo "$failed selftest check(s) failed."
    exit 1
fi
