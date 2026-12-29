#!/usr/bin/env bash
# The local Kubernetes cluster (ADR 0026): k3d on this machine.
#
#   cluster.sh up [variant]   create or start it, install a variant, check its address
#                             (one that Argo CD owns is left to it)
#   cluster.sh down           remove it and all its data
source "$(dirname "$0")/lib.sh"
source "$(dirname "$0")/cluster-lib.sh"
source "$(dirname "$0")/gitea-lib.sh"

up() {
    local variant="${1:-}" all
    if [[ -z "$variant" ]]; then
        all="$(variants)"
        variant=demo
        [[ -n "$all" && "$(wc -l <<< "$all")" -eq 1 ]] && variant="$all"
        [[ -f "$REPO_DIR/variants/$variant.json" ]] ||
            die "usage: just cluster-up <variant>   (variants: $(tr '\n' ' ' <<< "$all"))"
    fi
    [[ -f "$REPO_DIR/variants/$variant.json" ]] ||
        die "no such variant: $variant   (variants: $(variants | tr '\n' ' '))"
    local file
    file="$(require_values_file "$variant")" || exit 1
    require docker k3d kubectl helm openssl curl jq
    # release and namespace are one name
    local name="skali-$variant" address
    address="$(values_address "$name" "$file")" || exit 1

    mkdir -p "$SKALI_CLUSTER_DIR"
    chmod 700 "$SKALI_CLUSTER_DIR"
    start_cluster
    create_authority
    install_cert_manager
    install_cloudnative_pg
    install_barman_cloud
    install_mailpit
    echo "Mails sent here show in Mailpit at https://mailpit.localhost"

    local url="https://$address" database lost
    database="$(backed_up_database "$name" "$file")" || exit 1
    keep_backup_storage "$variant" "$database"
    # Argo CD is then the one that installs it: two would undo each other
    if argocd_owns "$name"; then
        check_address "$name" "$url"
        echo "Argo CD owns $name, so cluster-up leaves it as it is: 'just try' brings the latest main there."
        trust_hint "$url"
        echo "skali is at $url"
        return
    fi

    if lost="$(lost_database "$variant" "$database")"; then
        die "$lost"
    fi

    local program site
    build_and_load "$REPO_DIR" "$SKALI_DIR" "$variant"

    grep -qxF "$name" "$installed_list" 2> /dev/null || echo "$name" >> "$installed_list"
    # 10 minutes are long enough for a new database: the migration is retried
    # until it is up. One wait of `skali migrate` for a running tick, 5 minutes
    # at most, fits in them too; a second one does not, once stopping and
    # starting are counted.
    local error hint=""
    # local deployments send to Mailpit. The values file's mail is removed first
    # as a whole: a login left of it would keep skali from starting
    local mail='mail={"host":"mailpit.mailpit.svc","port":1025,"tls":"none","from":"skali@skali.localhost","testInbox":true}'
    # a database that `just db-restore` made is taken over (--take-ownership)
    # stderr is kept apart, to see why helm gave up
    if ! { error="$(helm_cluster upgrade --install "$name" "$SKALI_DIR/deploy/chart" \
        --namespace "$name" --create-namespace --take-ownership -f "$file" \
        --set-string "images.program=$program" --set-string "images.site=$site" \
        --set-json mail=null --set-json "$mail" --wait --timeout 10m 2>&1 1>&3)"; } 3>&1; then
        echo "$error" >&2
        if grep -qE 'deadline exceeded|timed out' <<< "$error"; then
            hint="Helm's time ran out: a running tick can be the cause, since skali migrate waits for it;"
            hint+=" the update goes on by itself when the tick ends"
        fi
        deployment_failed "$name did not install"
    fi
    [[ -z "$error" ]] || echo "$error" >&2

    check_address "$name" "$url"
    trust_hint "$url"
    echo "skali is at $url"
}

down() {
    require docker k3d jq
    if [[ -z "$(cluster_state)" ]]; then
        echo "there is no local cluster"
        return
    fi
    local names=""
    [[ -f "$installed_list" ]] && names="$(tr '\n' ' ' < "$installed_list")"
    ! work_is_on_gitea || disconnect_gitea
    k3d cluster delete "$SKALI_CLUSTER"
    rm -f "$KUBECONFIG" "$installed_list" "$SKALI_CLUSTER_DIR/argocd-password"
    echo "removed the local cluster; all its data is deleted"
    echo "deployments that were in it: ${names:-none}"
    echo "the certificate authority is kept in $SKALI_AUTHORITY_DIR"
}

case "${1:-}" in
    up) up "${2:-}" ;;
    down) down ;;
    *) die "usage: cluster.sh up [variant] | down" ;;
esac
