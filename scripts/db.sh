#!/usr/bin/env bash
# db.sh up|down: the local Postgres for development and tests, in Docker.
# Safe to run again.
source "$(dirname "$0")/lib.sh"

command -v docker > /dev/null 2>&1 || die "docker is not installed; run 'just setup'"

exists() {
    [[ -n "$(docker ps -aq -f "name=^$SKALI_DB_CONTAINER\$")" ]]
}

case "${1:-}" in
    up)
        # a container made before it was to have the policy; its data stays
        if local_db_lacks_restart_policy; then
            docker update --restart "$SKALI_DB_RESTART" "$SKALI_DB_CONTAINER" > /dev/null
        fi
        if local_db_running; then
            :
        elif exists; then
            docker start "$SKALI_DB_CONTAINER" > /dev/null
        else
            docker run -d --name "$SKALI_DB_CONTAINER" --restart "$SKALI_DB_RESTART" \
                -e POSTGRES_PASSWORD=skali -e POSTGRES_DB=skali \
                -p "127.0.0.1:$SKALI_DB_PORT:5432" \
                "postgres:$SKALI_POSTGRES_MAJOR" > /dev/null
        fi
        # over TCP, which Postgres does not open while it sets itself up
        ready=false
        for _ in $(seq 1 30); do
            if docker exec "$SKALI_DB_CONTAINER" pg_isready -h 127.0.0.1 -U postgres -q 2> /dev/null; then
                ready=true
                break
            fi
            sleep 1
        done
        $ready || die "Postgres does not accept connections after 30 seconds: see 'docker logs $SKALI_DB_CONTAINER'"
        echo "Postgres $SKALI_POSTGRES_MAJOR is up. To use it:"
        echo "SKALI_DATABASE_URL=$SKALI_DB_LOCAL_URL"
        ;;
    down)
        if exists; then
            docker stop "$SKALI_DB_CONTAINER" > /dev/null
            docker rm "$SKALI_DB_CONTAINER" > /dev/null
        fi
        echo "Postgres is down."
        ;;
    *) die "usage: db.sh up|down" ;;
esac
