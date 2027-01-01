#!/usr/bin/env bash
# up.sh up|down|ready: what skali's checks need, Docker and the database. A
# wrapper: it starts and stops nothing itself, it calls the recipes that do.
# `up` also says how the local cluster is. `ready` starts nothing, does not look
# at the cluster, and is silent when all is ready.
source "$(dirname "$0")/lib.sh"

url="${SKALI_DATABASE_URL:-}"
needs_docker="postgres: missing: it needs Docker, or SKALI_DATABASE_URL set to a database"
url_down="postgres: missing: the database at SKALI_DATABASE_URL does not accept connections: start it, or unset SKALI_DATABASE_URL to use the local one"

# Prints why Docker cannot be used, and fails; silent when it can
docker_problem() {
    if ! command -v docker > /dev/null 2>&1; then
        echo "Docker is not installed: run 'just setup'"
        return 1
    fi
    if ! docker info > /dev/null 2>&1; then
        echo "Docker does not answer: start it (sudo systemctl start docker); if it runs, 'just setup' puts you in the docker group"
        return 1
    fi
}

# Whether the database accepts connections: the configured one, else the local
# one, asked over TCP, which it does not open while it sets itself up
database_accepts() {
    if [[ -n "$url" ]]; then
        pg_isready -q -d "$url"
    else
        local_db_running &&
            docker exec "$SKALI_DB_CONTAINER" pg_isready -h 127.0.0.1 -U postgres -q 2> /dev/null
    fi
}

up() {
    local status=0 problem done_="started" policy="" out why
    if problem="$(docker_problem)"; then
        echo "docker: already up"
    else
        echo "docker: missing: $problem"
        status=1
    fi
    if [[ -n "$url" ]]; then
        for _ in $(seq 1 30); do
            ! database_accepts || break
            sleep 1
        done
        if database_accepts; then
            echo "postgres: already up (SKALI_DATABASE_URL)"
        else
            echo "$url_down"
            status=1
        fi
    elif [[ $status -ne 0 ]]; then
        echo "$needs_docker"
    elif database_accepts && ! local_db_lacks_restart_policy; then
        echo "postgres: already up"
    else
        ! local_db_running || done_="already up"
        ! local_db_lacks_restart_policy || policy=", restart policy set to $SKALI_DB_RESTART"
        if out="$(just db-up 2>&1 > /dev/null)"; then
            echo "postgres: $done_$policy"
        else
            why="$(grep -i -m1 error <<< "$out" || tail -n 1 <<< "$out")"
            if [[ "$why" == "error: "* ]]; then
                why="${why#error: }"
            else
                why="$why (run 'just db-up' to see all of it)"
            fi
            echo "postgres: missing: $why"
            status=1
        fi
    fi
    cluster
    [[ $status -eq 0 ]] || return 1
    just ready
}

# The line about the local cluster, as information only: it never fails `up`
cluster() {
    local state
    if state="$(cluster_state 2>&1)"; then
        echo "cluster: ${state:-none}"
    else
        # the last line is cluster_state's own reason, after what k3d wrote
        state="${state##*$'\n'}"
        echo "cluster: unknown: ${state#error: }"
    fi
}

ready() {
    local status=0 problem
    if ! problem="$(docker_problem)"; then
        echo "docker: missing: $problem"
        status=1
    fi
    if [[ -z "$url" && $status -ne 0 ]]; then
        echo "$needs_docker"
    elif ! database_accepts; then
        if [[ -n "$url" ]]; then
            echo "$url_down"
        else
            echo "postgres: missing: the local Postgres does not run or does not accept connections: run 'just up'"
        fi
        status=1
    fi
    return $status
}

down() {
    if docker_problem > /dev/null; then
        just db-down
    else
        echo "Docker does not answer: nothing was stopped."
    fi
}

case "${1:-}" in
    up) up || exit 1 ;;
    ready) ready || exit 1 ;;
    down) down ;;
    *) die "usage: up.sh up|down|ready" ;;
esac
