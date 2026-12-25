#!/usr/bin/env bash
# The local Kubernetes cluster (ADR 0026): k3d on this machine.
#
#   cluster.sh up [variant]   create or start it, install a variant, check its address
#   cluster.sh down           remove it and all its data
source "$(dirname "$0")/lib.sh"

# A configuration of skali's own: the user's current one is never read or
# changed. k3d follows KUBECONFIG; kubectl and helm are also told outright.
export KUBECONFIG="$SKALI_CLUSTER_DIR/kubeconfig" KUBECACHEDIR="$SKALI_CLUSTER_DIR/cache"
unset HELM_KUBEAPISERVER HELM_KUBECONTEXT HELM_KUBETOKEN HELM_KUBEASUSER HELM_KUBEASGROUPS HELM_KUBECAFILE

kube() { kubectl --kubeconfig "$KUBECONFIG" "$@"; }
helm_cluster() { helm --kubeconfig "$KUBECONFIG" "$@"; }

# The names of what was installed, so that `down` can say it also when the
# cluster is stopped
installed_list="$SKALI_CLUSTER_DIR/deployments"

# True when something on this machine answers on port 443
port_in_use() {
    (exec 3<> /dev/tcp/127.0.0.1/443) 2> /dev/null
}

start_cluster() {
    local state
    state="$(cluster_state)"
    if [[ "$state" != running ]] && port_in_use; then
        die "port 443 on this machine is already in use: stop what listens on it, then run 'just cluster-up' again"
    fi
    case "$state" in
        "")
            rm -f "$installed_list"
            # only the HTTPS port, and it and the cluster's API only on this machine
            k3d cluster create "$SKALI_CLUSTER" --image "rancher/k3s:$SKALI_K3S_VERSION" \
                --api-port 127.0.0.1:random --port 127.0.0.1:443:443@loadbalancer \
                --kubeconfig-update-default=false --kubeconfig-switch-context=false \
                --wait --timeout 5m
            ;;
        stopped) k3d cluster start "$SKALI_CLUSTER" --wait --timeout 5m ;;
    esac
    (umask 077 && k3d kubeconfig get "$SKALI_CLUSTER" > "$KUBECONFIG")
}

# The certificate authority, made once: it may sign for localhost names only,
# and no address by number
create_authority() {
    [[ -f "$SKALI_AUTHORITY_DIR/ca.crt" && -f "$SKALI_AUTHORITY_DIR/ca.key" ]] && return
    [[ ! -e "$SKALI_AUTHORITY_DIR" ]] ||
        die "$SKALI_AUTHORITY_DIR lacks ca.crt or ca.key: remove the folder to make a new authority"
    local new="$SKALI_AUTHORITY_DIR.new"
    rm -rf "$new"
    (
        umask 077
        mkdir -p "$new"
        openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 3650 \
            -keyout "$new/ca.key" -out "$new/ca.crt" -config <(
                cat << 'CONF'
[req]
prompt = no
distinguished_name = name
x509_extensions = authority
[name]
CN = skali local authority
[authority]
basicConstraints = critical, CA:TRUE, pathlen:0
keyUsage = critical, keyCertSign, cRLSign
subjectKeyIdentifier = hash
nameConstraints = critical, permitted;DNS:localhost, excluded;IP:0.0.0.0/0.0.0.0, excluded;IP:0:0:0:0:0:0:0:0/0:0:0:0:0:0:0:0
CONF
            )
    ) || die "openssl could not make the certificate authority"
    mv "$new" "$SKALI_AUTHORITY_DIR"
    echo "made a local certificate authority in $SKALI_AUTHORITY_DIR"
}

# install_failed <what>: ends an install that did not work, after its reason has
# been shown, saying where to look. $variant is the one being installed.
install_failed() {
    [[ -z "${hint:-}" ]] || echo "$hint" >&2
    die "$1: see above; 'just status $variant' and 'just logs $variant' show more"
}

# tool_failed <name> <namespace>: a shared tool did not install
tool_failed() {
    kube -n "$2" get pods >&2 || true
    echo "last events in $2:" >&2
    kube -n "$2" get events -o json |
        jq -r '.items | sort_by(.lastTimestamp // .eventTime) | .[-10:][]
            | "  \(.involvedObject.name): \(.reason): \(.message)"' >&2 || true
    install_failed "$1 did not install"
}

# deployment_failed <what>: shows the overview of the variant's deployment, with
# the log or the events of what is not healthy, and names those parts
deployment_failed() {
    local overview failing
    overview="$("$SKALI_DIR/scripts/cluster-status.sh" "$variant" 2>&1)" || true
    printf '%s\n' "$overview" >&2
    failing="$(sed -n 's/^not healthy: //p' <<< "$overview")"
    install_failed "$1${failing:+, not healthy: $failing}"
}

# cert-manager, apart from the skali chart, and the issuer that uses the authority
install_cert_manager() {
    helm_cluster upgrade --install cert-manager oci://quay.io/jetstack/charts/cert-manager \
        --version "$SKALI_CERT_MANAGER_VERSION" --namespace cert-manager --create-namespace \
        --set crds.enabled=true --wait --timeout 5m ||
        tool_failed cert-manager cert-manager
    kube -n cert-manager create secret tls skali-local-authority \
        --cert "$SKALI_AUTHORITY_DIR/ca.crt" --key "$SKALI_AUTHORITY_DIR/ca.key" \
        --dry-run=client -o yaml | kube apply -f -
    kube apply -f "$SKALI_DIR/deploy/cluster/issuer.yaml"
}

# The operator that runs the databases, apart from the skali chart
install_cloudnative_pg() {
    helm_cluster upgrade --install cloudnative-pg oci://ghcr.io/cloudnative-pg/charts/cloudnative-pg \
        --version "$SKALI_CNPG_CHART_VERSION" --namespace cnpg-system --create-namespace \
        --wait --timeout 5m ||
        tool_failed CloudNativePG cnpg-system
}

# answers <url>: prints what it answers with, checked against the authority
answers() {
    local check=(curl --fail --max-time 10 --cacert "$SKALI_AUTHORITY_DIR/ca.crt" "$1")
    # quietly: until Traefik has the certificate, an attempt fails
    if ! "${check[@]}" -s --retry 30 --retry-delay 2 --retry-all-errors; then
        "${check[@]}" -sS > /dev/null || true # says why
        return 1
    fi
}

# values_address <release> <values file>: prints the address the values file
# sets. It renders the chart, before anything is built or installed, so that a
# value the chart does not know ends here, named.
values_address() {
    local ingress
    ingress="$(helm template "$1" "$SKALI_DIR/deploy/chart" -f "$2" --show-only templates/ingress.yaml \
        --set-string images.program=unbuilt --set-string images.site=unbuilt)" ||
        die "$2: the chart refuses these values, see above"
    sed -n 's/^ *- host: "\(.*\)"$/\1/p' <<< "$ingress"
}

up() {
    local variant="${1:-}" all
    if [[ -z "$variant" ]]; then
        all="$(variants)"
        variant=demo
        [[ -n "$all" && "$(wc -l <<< "$all")" -eq 1 ]] && variant="$all"
        [[ -f "$REPO_DIR/variants/$variant.toml" ]] ||
            die "usage: just cluster-up <variant>   (variants: $(tr '\n' ' ' <<< "$all"))"
    fi
    [[ -f "$REPO_DIR/variants/$variant.toml" ]] ||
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

    local images site program
    images="$("$SKALI_DIR/scripts/package.sh" "$variant")" || exit 1
    program="$(sed -n 's/^program=//p' <<< "$images")"
    site="$(sed -n 's/^site=//p' <<< "$images")"
    k3d image import "$program" "$site" --cluster "$SKALI_CLUSTER"

    grep -qxF "$name" "$installed_list" 2> /dev/null || echo "$name" >> "$installed_list"
    # 10 minutes are long enough for a new database: the migration is retried
    # until it is up. One wait of `skali migrate` for a running tick, 5 minutes
    # at most, fits in them too; a second one does not, once stopping and
    # starting are counted.
    local error hint=""
    # stderr is kept apart, to see why helm gave up
    if ! { error="$(helm_cluster upgrade --install "$name" "$SKALI_DIR/deploy/chart" \
        --namespace "$name" --create-namespace -f "$file" \
        --set-string "images.program=$program" --set-string "images.site=$site" --wait --timeout 10m 2>&1 1>&3)"; } 3>&1; then
        echo "$error" >&2
        if grep -qE 'deadline exceeded|timed out' <<< "$error"; then
            hint="Helm's time ran out: a running tick can be the cause, since skali migrate waits for it;"
            hint+=" the update goes on by itself when the tick ends"
        fi
        deployment_failed "$name did not install"
    fi
    [[ -z "$error" ]] || echo "$error" >&2

    local url="https://$address" page health
    page="$(answers "$url/")" || deployment_failed "$name is installed, but $url does not answer"
    grep -q 'id="root"' <<< "$page" || deployment_failed "$url answers, but not with the panel's start page"
    health="$(answers "$url/api/healthz")" ||
        deployment_failed "$name is installed, but $url/api/healthz does not answer"
    jq -e '.status == "ok"' <<< "$health" > /dev/null 2>&1 ||
        deployment_failed "$url/api/healthz answers, but not that skali is well"

    if ! curl -sS -o /dev/null --max-time 10 "$url/" 2> /dev/null; then
        echo "This machine does not trust the local certificate authority yet, so a browser warns about"
        echo "the address; 'just cluster-trust' fixes that."
    fi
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
    k3d cluster delete "$SKALI_CLUSTER"
    rm -f "$KUBECONFIG" "$installed_list"
    echo "removed the local cluster; all its data is deleted"
    echo "deployments that were in it: ${names:-none}"
    echo "the certificate authority is kept in $SKALI_AUTHORITY_DIR"
}

case "${1:-}" in
    up) up "${2:-}" ;;
    down) down ;;
    *) die "usage: cluster.sh up [variant] | down" ;;
esac
