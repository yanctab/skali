#!/usr/bin/env bash
# Tests `just up`, `just down` and `just ready` with a copy of skali in a
# temporary repo. docker, pg_isready, k3d and sleep are stand-ins (system
# boundaries), so the machine's own Docker and database are never touched.
# Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR SKALI_DATABASE_URL SKALI_CLUSTER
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

# The container skali-postgres is files in $STATE: `container` while it exists,
# `running` while it runs, `policy` holds its restart policy. `starting` holds how often pg_isready still fails
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
echo "docker $*" >> "$STATE/calls"
[[ ! -e "$STATE/docker-down" ]] || { echo "Cannot connect to the Docker daemon" >&2; exit 1; }
case "$1" in
    ps)
        file=running
        [[ "$2" != -aq ]] || file=container
        [[ ! -e "$STATE/$file" ]] || echo abc123
        ;;
    run | start)
        [[ ! -e "$STATE/port-taken" ]] || {
            printf 'docker: Error response from daemon: port is already allocated\n\nRun docker help\n' >&2
            exit 125
        }
        touch "$STATE/container" "$STATE/running"
        # as Docker: a new container has the policy `no` unless one is given
        if [[ "$1" == run ]]; then
            policy=no
            [[ ! " $* " =~ " --restart "([^ ]+) ]] || policy="${BASH_REMATCH[1]}"
            echo "$policy" > "$STATE/policy"
        fi
        ;;
    stop) rm -f "$STATE/running" ;;
    rm) rm -f "$STATE/container" ;;
    container) # inspect, of the restart policy only
        [[ -e "$STATE/container" ]] || exit 1
        cat "$STATE/policy" 2> /dev/null || echo no
        ;;
    update) [[ "$2" != --restart ]] || echo "$3" > "$STATE/policy" ;;
    exec)
        [[ -e "$STATE/running" ]] || exit 1
        left="$(cat "$STATE/starting" 2> /dev/null || echo 0)"
        [[ "$left" == 0 ]] || { echo $((left - 1)) > "$STATE/starting"; exit 2; }
        ;;
esac
STUB
# a configured database: reachable unless $STATE/url-down exists
cat > "$tmp/bin/pg_isready" << 'STUB'
#!/usr/bin/env bash
[[ "$*" == "-q -d postgres://ann@db.club.example/skali" && ! -e "$STATE/url-down" ]]
STUB
cat > "$tmp/bin/k3d" << 'STUB'
#!/usr/bin/env bash
echo "k3d $*" >> "$STATE/calls"
# real k3d cannot list the clusters without Docker
[[ ! -e "$STATE/k3d-down" && ! -e "$STATE/docker-down" ]] || { echo "FATA[0000] Failed to list clusters" >&2; exit 1; }
# the cluster skali runs while $STATE/cluster holds its number of running servers
if [[ -e "$STATE/cluster" ]]; then
    printf '[{"name":"skali","serversRunning":%s}]\n' "$(cat "$STATE/cluster")"
else
    echo '[]'
fi
STUB
printf '#!/usr/bin/env bash\n' > "$tmp/bin/sleep"
chmod +x "$tmp/bin"/*

fresh() { # a machine where Docker runs and there is no container
    rm -rf "$state"
    mkdir -p "$state"
    : > "$state/calls"
}

run() { # run <recipe>, in the temporary repo, among the stand-ins
    env -C "$repo" STATE="$state" PATH="$tmp/bin:$PATH" just "$1"
}

# gives <exit status> <recipe> <line...>: the recipe exits so and prints these lines
gives() {
    local status="$1" recipe="$2" got=0 out
    shift 2
    out="$(run "$recipe" 2>&1)" || got=$?
    [[ "$got" == "$status" ]] || { echo "exit $got, expected $status:"; echo "$out"; return 1; }
    diff <(printf '%s\n' "$@") <(echo "$out")
}

up_starts_postgres() {
    fresh
    echo 2 > "$state/starting"
    gives 0 up "docker: already up" "postgres: started" "cluster: none" &&
        [[ -e "$state/running" && "$(cat "$state/starting")" == 0 ]]
}
check "up starts Postgres, waits for it and prints a line per piece" up_starts_postgres

up_twice() {
    fresh
    run up > /dev/null 2>&1 || return 1
    : > "$state/calls"
    gives 0 up "docker: already up" "postgres: already up" "cluster: none" &&
        ! grep -E '^docker (run|start|stop|rm) ' "$state/calls"
}
check "up a second time changes nothing and reports each piece as already up" up_twice

up_starts_stopped_container() {
    fresh
    touch "$state/container"
    echo unless-stopped > "$state/policy"
    gives 0 up "docker: already up" "postgres: started" "cluster: none" && grep -q '^docker start ' "$state/calls"
}
check "up starts a stopped container" up_starts_stopped_container

no_docker="docker: missing: Docker does not answer: start it (sudo systemctl start docker); if it runs, 'just setup' puts you in the docker group"
no_postgres="postgres: missing: it needs Docker, or SKALI_DATABASE_URL set to a database"
no_cluster_answer="cluster: unknown: k3d could not list the clusters: is Docker running?"

up_without_docker() {
    fresh
    touch "$state/docker-down"
    gives 1 up "$no_docker" "$no_postgres" "$no_cluster_answer"
}
check "up without Docker says how to fix it and fails" up_without_docker

url=postgres://ann@db.club.example/skali

up_with_url() {
    fresh
    SKALI_DATABASE_URL=$url gives 0 up "docker: already up" "postgres: already up (SKALI_DATABASE_URL)" "cluster: none" &&
        [[ ! -e "$state/container" ]]
}
check "up counts a reachable SKALI_DATABASE_URL as the database" up_with_url

url_down="postgres: missing: the database at SKALI_DATABASE_URL does not accept connections: start it, or unset SKALI_DATABASE_URL to use the local one"

up_with_unreachable_url() {
    fresh
    touch "$state/url-down"
    SKALI_DATABASE_URL=$url gives 1 up "docker: already up" "$url_down" "cluster: none" && [[ ! -e "$state/container" ]]
}
check "up fails when the database at SKALI_DATABASE_URL does not accept connections" up_with_unreachable_url

up_never_ready() {
    fresh
    echo 1000 > "$state/starting"
    gives 1 up "docker: already up" \
        "postgres: missing: Postgres does not accept connections after 30 seconds: see 'docker logs skali-postgres'" "cluster: none"
}
check "up fails when Postgres does not accept connections in time" up_never_ready

up_cannot_start() {
    fresh
    touch "$state/port-taken"
    gives 1 up "docker: already up" \
        "postgres: missing: docker: Error response from daemon: port is already allocated (run 'just db-up' to see all of it)" "cluster: none"
}
check "up says on one line why Postgres could not be started" up_cannot_start

up_reports_the_cluster() {
    fresh
    echo 1 > "$state/cluster"
    gives 0 up "docker: already up" "postgres: started" "cluster: running" || return 1
    echo 0 > "$state/cluster"
    gives 0 up "docker: already up" "postgres: already up" "cluster: stopped"
}
check "up says whether the cluster runs, is stopped or is not there" up_reports_the_cluster

up_when_k3d_cannot_answer() {
    fresh
    touch "$state/k3d-down"
    gives 0 up "docker: already up" "postgres: started" "$no_cluster_answer"
}
check "up still succeeds when k3d cannot say how the cluster is" up_when_k3d_cannot_answer

ready_when_ready() {
    fresh
    run up > /dev/null 2>&1 || return 1
    : > "$state/calls"
    [[ -z "$(run ready 2>&1)" ]] && run ready && ! grep '^k3d ' "$state/calls"
}
check "ready is silent when Docker and the database are ready, and leaves the cluster out" ready_when_ready

ready_without_postgres() {
    fresh
    gives 1 ready "postgres: missing: the local Postgres does not run or does not accept connections: run 'just up'" &&
        ! grep -E '^docker (run|start) ' "$state/calls"
}
check "ready names the missing database and starts nothing" ready_without_postgres

ready_without_docker() {
    fresh
    touch "$state/docker-down"
    gives 1 ready "$no_docker" "$no_postgres"
}
check "ready prints a line per missing piece" ready_without_docker

ready_with_url() {
    fresh
    SKALI_DATABASE_URL=$url run ready || return 1
    touch "$state/url-down"
    SKALI_DATABASE_URL=$url gives 1 ready "$url_down"
}
check "ready takes SKALI_DATABASE_URL in place of the local Postgres" ready_with_url

has_restart_policy() { [[ "$(cat "$state/policy")" == unless-stopped ]]; }

new_container_restarts() {
    local recipe
    for recipe in up db-up; do
        fresh
        run "$recipe" > /dev/null 2>&1 && has_restart_policy || { echo "made by just $recipe"; return 1; }
    done
}
check "a Postgres container made by up or db-up starts again after a restart of the machine" new_container_restarts

# a container made before it was to have the restart policy
old_container() { # old_container [running]
    fresh
    touch "$state/container"
    [[ $# -eq 0 ]] || touch "$state/running"
    echo no > "$state/policy"
}

# the container got the policy and is the same one, so its data is kept
kept_and_restarts() { has_restart_policy && ! grep -E '^docker (run|rm) ' "$state/calls"; }

up_gives_the_policy() {
    old_container running
    gives 0 up "docker: already up" "postgres: already up, restart policy set to unless-stopped" "cluster: none" &&
        kept_and_restarts || return 1
    old_container
    gives 0 up "docker: already up" "postgres: started, restart policy set to unless-stopped" "cluster: none" &&
        kept_and_restarts
}
check "up gives a container without the restart policy one, keeps it and says so" up_gives_the_policy

up_leaves_the_policy() {
    old_container running
    echo unless-stopped > "$state/policy"
    gives 0 up "docker: already up" "postgres: already up" "cluster: none" &&
        ! grep -E '^docker (run|start|stop|rm|update) ' "$state/calls"
}
check "up changes nothing on a container that has the restart policy" up_leaves_the_policy

down_stops() {
    fresh
    run up > /dev/null 2>&1 || return 1
    gives 0 down "Postgres is down." && [[ ! -e "$state/running" ]]
}
check "down stops what up started" down_stops

down_when_down() {
    fresh
    gives 0 down "Postgres is down." || return 1
    touch "$state/docker-down"
    gives 0 down "Docker does not answer: nothing was stopped."
}
check "down is harmless when everything is down already" down_when_down

if [[ $failed -ne 0 ]]; then
    echo "$failed selftest check(s) failed."
    exit 1
fi
