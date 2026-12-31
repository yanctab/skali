#!/usr/bin/env bash
# The storage of the backups (ADR 0035 P2): RustFS, an S3 server in one
# container on this machine, outside the cluster.
#
#   backup-storage.sh up <deployment>   start it with the access in the deployment's secrets
#   backup-storage.sh keep [deployment] what cluster-up and argocd-up do: start the one there is; make
#                                       one that was removed again on the kept volume, for a
#                                       deployment with backups
#   backup-storage.sh down              stop and remove the container; its data is kept
#   backup-storage.sh delete            delete it and its data
#
# As the cluster's nodes, it starts again after a restart of the machine, unless
# it was stopped.
#
# It is on the cluster's Docker network only, with no port on this machine, so
# no other machine reaches it. Its data is a Docker volume of its own, which
# `just cluster-down` leaves alone.
source "$(dirname "$0")/lib.sh"
source "$(dirname "$0")/secrets-lib.sh"

name="$SKALI_BACKUP_STORAGE" # the container, its volume and its host name
network="k3d-$SKALI_CLUSTER"

# Removes the container, not the volume
remove_container() {
    [[ -z "$(docker ps -aq -f "name=^$name\$")" ]] || docker rm -f "$name" > /dev/null
}

up() {
    require jq
    read_storage_access "$1"
    docker network inspect "$network" > /dev/null 2>&1 ||
        die "there is no network of the local cluster to put the storage on: run 'just cluster-up' first"
    remove_container
    local alias=()
    # the chart names the storage alike in every cluster
    [[ "$name" == "$SKALI_BACKUP_STORAGE_HOST" ]] || alias=(--network-alias "$SKALI_BACKUP_STORAGE_HOST")
    # the access goes in the environment: arguments show in the process list
    RUSTFS_ACCESS_KEY="$(storage_access | jq -r .ACCESS_KEY_ID)" \
        RUSTFS_SECRET_KEY="$(storage_access | jq -r .ACCESS_SECRET_KEY)" \
        docker run -d --name "$name" --restart unless-stopped --network "$network" "${alias[@]+"${alias[@]}"}" -v "$name:/data" \
        -e RUSTFS_ACCESS_KEY -e RUSTFS_SECRET_KEY -e RUSTFS_CONSOLE_ENABLE=false \
        "$SKALI_RUSTFS_IMAGE" > /dev/null
    local _
    for _ in $(seq 1 30); do
        if docker exec "$name" curl -fsS -o /dev/null http://localhost:9000/health > /dev/null 2>&1; then
            echo "the backup storage is up; in the cluster it is http://$SKALI_BACKUP_STORAGE_HOST:9000"
            return
        fi
        sleep 1
    done
    die "the backup storage does not answer: 'docker logs $name' says why"
}

keep() {
    if [[ -n "$(docker ps -aq -f "name=^$name\$")" ]]; then
        # one from before this had no restart policy
        docker update --restart unless-stopped "$name" > /dev/null
        local error
        ! error="$(docker start "$name" 2>&1 > /dev/null)" || return 0
        # it cannot start when the network it was on is gone: it is then made
        # again, which is no fault, so Docker's lines about that are left out
        [[ "$error" == *"network "*" not found"* ]] || echo "$error" >&2
    fi
    # without a volume there never was a storage here, or it was deleted
    [[ -n "$1" && -n "$(docker volume ls -q -f "name=^$name\$")" ]] || return 0
    up "$1"
}

command -v docker > /dev/null 2>&1 || die "docker is not installed; run 'just setup'"
case "${1:-}" in
    up) up "${2:-}" ;;
    keep) keep "${2:-}" ;;
    down)
        remove_container
        echo "the backup storage is down; its data is kept"
        ;;
    delete)
        remove_container
        [[ -z "$(docker volume ls -q -f "name=^$name\$")" ]] || docker volume rm "$name" > /dev/null
        echo "the backup storage and all backups in it are deleted"
        ;;
    *) die "usage: backup-storage.sh up <deployment> | keep [deployment] | down | delete" ;;
esac
