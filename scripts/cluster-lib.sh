# What the scripts that act on the local cluster share: cluster.sh, argocd.sh
# and try.sh. Sourced after lib.sh, not run.

# A configuration of skali's own: the user's current one is never read or
# changed. k3d follows KUBECONFIG; kubectl and helm are also told outright.
export KUBECONFIG="$SKALI_CLUSTER_DIR/kubeconfig" KUBECACHEDIR="$SKALI_CLUSTER_DIR/cache"
unset HELM_KUBEAPISERVER HELM_KUBECONTEXT HELM_KUBETOKEN HELM_KUBEASUSER HELM_KUBEASGROUPS HELM_KUBECAFILE

kube() { kubectl --kubeconfig "$KUBECONFIG" "$@"; }
helm_cluster() { helm --kubeconfig "$KUBECONFIG" "$@"; }

# The names of what was installed, so that `down` can say it also when the
# cluster is stopped
installed_list="$SKALI_CLUSTER_DIR/deployments"

# True when something on this machine answers on the cluster's port
port_in_use() {
    (exec 3<> "/dev/tcp/127.0.0.1/$SKALI_HTTPS_PORT") 2> /dev/null
}

# curl to an address of the cluster, whose port need not be 443: the addresses
# stay as they are, and curl connects to the port
cluster_curl() {
    local to=()
    ((SKALI_HTTPS_PORT == 443)) || to=(--connect-to "::127.0.0.1:$SKALI_HTTPS_PORT")
    curl "${to[@]+"${to[@]}"}" "$@"
}

start_cluster() {
    local state
    state="$(cluster_state)"
    if [[ "$state" != running ]] && port_in_use; then
        die "port $SKALI_HTTPS_PORT on this machine is already in use: stop what listens on it, then run 'just cluster-up' again"
    fi
    case "$state" in
        "")
            rm -f "$installed_list"
            # only the HTTPS port, and it and the cluster's API only on this machine
            k3d cluster create "$SKALI_CLUSTER" --image "rancher/k3s:$SKALI_K3S_VERSION" \
                --api-port 127.0.0.1:random --port "127.0.0.1:$SKALI_HTTPS_PORT:443@loadbalancer" \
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

# The operator's plugin that backs the databases up, apart from the skali chart.
# It goes next to the operator, which finds it there.
install_barman_cloud() {
    helm_cluster upgrade --install plugin-barman-cloud oci://ghcr.io/cloudnative-pg/charts/plugin-barman-cloud \
        --version "$SKALI_BARMAN_PLUGIN_CHART_VERSION" --namespace cnpg-system --wait --timeout 5m ||
        tool_failed "the Barman Cloud plugin" cnpg-system
}

# Mailpit, a fake SMTP server with a web inbox, apart from the skali chart: the
# local deployments send their mail to it
install_mailpit() {
    kube apply -f "$SKALI_DIR/deploy/cluster/mailpit.yaml" &&
        kube -n mailpit rollout status deployment/mailpit --timeout=5m ||
        tool_failed Mailpit mailpit
    answers https://mailpit.localhost/ > /dev/null ||
        tool_failed "Mailpit's inbox at https://mailpit.localhost" mailpit
}

# answers <url>: prints what it answers with, checked against the authority
answers() {
    local check=(cluster_curl --fail --max-time 10 --cacert "$SKALI_AUTHORITY_DIR/ca.crt" "$1")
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

# build_and_load <repo> <skali> <variant>: builds the variant's images from that
# repo, loads them into the cluster and sets `program` and `site` to their names
build_and_load() {
    local images
    images="$(REPO_DIR="$1" SKALI_DIR="$2" "$2/scripts/package.sh" "$3")" || exit 1
    program="$(sed -n 's/^program=//p' <<< "$images")"
    site="$(sed -n 's/^site=//p' <<< "$images")"
    k3d image import "$program" "$site" --cluster "$SKALI_CLUSTER" ||
        die "the images could not be loaded into the cluster"
}

# check_address <name> <url>: the deployment answers there, and is well.
# $variant is the one it was installed from.
check_address() {
    local page health
    page="$(answers "$2/")" || deployment_failed "$1 is installed, but $2 does not answer"
    grep -q 'id="root"' <<< "$page" || deployment_failed "$2 answers, but not with the panel's start page"
    health="$(answers "$2/api/healthz")" ||
        deployment_failed "$1 is installed, but $2/api/healthz does not answer"
    jq -e '.status == "ok"' <<< "$health" > /dev/null 2>&1 ||
        deployment_failed "$2/api/healthz answers, but not that skali is well"
}

# trust_hint <url>: says so when this machine does not trust the certificate
trust_hint() {
    if ! cluster_curl -sS -o /dev/null --max-time 10 "$1/" 2> /dev/null; then
        echo "This machine does not trust the local certificate authority yet, so a browser warns about"
        echo "the address; 'just cluster-trust' fixes that."
    fi
}

# argocd_owns <name>: Argo CD has an Application for that deployment. A cluster
# that cannot be asked ends here: the answer must not be taken for no.
argocd_owns() {
    local found
    found="$(kube get crd applications.argoproj.io --ignore-not-found -o name --request-timeout=10s)" ||
        die "the local cluster does not answer: run 'just status ${1#skali-}'"
    [[ -n "$found" ]] || return 1
    found="$(kube -n argocd get application.argoproj.io "$1" --ignore-not-found -o name --request-timeout=10s)" ||
        die "the local cluster does not answer: run 'just status ${1#skali-}'"
    [[ -n "$found" ]]
}

# backed_up_database <release> <values file> [helm flags]: prints the name of the
# database that the values make, when it is backed up; else nothing
backed_up_database() {
    local release="$1" file="$2" rendered
    shift 2
    rendered="$(helm template "$release" "$SKALI_DIR/deploy/chart" -f "$file" \
        --set-string images.program=unbuilt --set-string images.site=unbuilt "$@")" ||
        die "$file: the chart refuses these values, see above"
    awk '$1 == "kind:" { kind = $2 } kind == "ScheduledBackup" && $1 == "name:" { print $2; exit }' <<< "$rendered"
}

# keep_backup_storage <deployment> <database>: the storage of the backups runs,
# also after it was stopped or removed. A removed one needs the access in the
# secrets of a deployment with backups, which has a database here. That it
# cannot be started does not stop the cluster.
keep_backup_storage() {
    "$SKALI_DIR/scripts/backup-storage.sh" keep "${2:+$1}" ||
        echo "warning: the backup storage is not up, so nothing is backed up: 'just backup-storage-up $1' starts it" >&2
}

# storage_has_backups <namespace> <database>: the storage of the backups on this
# machine holds some under that name. It reads the volume, so that the storage
# need not run.
storage_has_backups() {
    local found
    found="$(docker volume ls -q -f "name=^$SKALI_BACKUP_STORAGE\$")" || die "Docker could not be asked about the backup storage"
    [[ -n "$found" ]] || return 1
    found="$(docker run --rm -v "$SKALI_BACKUP_STORAGE:/data:ro" --entrypoint find "$SKALI_RUSTFS_IMAGE" \
        /data -path "/data/skali-backups/$1/$2/*" -name xl.meta -print -quit)" ||
        die "the backup storage could not be read"
    [[ -n "$found" ]]
}

# lost_database <deployment> <database>: true, and says what to do, when the
# storage has backups of that database but the cluster does not have it. It must
# then not be made empty: it could not write its own log there, and retention
# would remove the old backups, all but the newest (ADR 0035).
lost_database() {
    local deployment="$1" database="$2" namespace="skali-$1" found
    [[ -n "$database" ]] || return 1
    found="$(kube -n "$namespace" get cluster.postgresql.cnpg.io "$database" --ignore-not-found -o name \
        --request-timeout=10s)" || die "the local cluster does not answer: run 'just status $deployment'"
    [[ -z "$found" ]] || return 1
    storage_has_backups "$namespace" "$database" || return 1
    echo "$deployment has no database $database, but the backup storage has backups under that name."
    echo "No empty database is made over them. To restore them into a new one:"
    echo "  just secrets-apply $deployment, just backup-storage-up $deployment, then"
    echo "  just db-restore $deployment --from $database --to \"<time>\""
    local production_flag=""
    [[ "$deployment" != demo-production && "$deployment" != "$SKALI_PRODUCTION_DEPLOYMENT" ]] ||
        production_flag=" --production"
    echo "and use it as the README says under Backups. To start without the old data instead,"
    echo "'just db-backups-remove $deployment$production_flag' removes the backups of $deployment."
}
