#!/usr/bin/env bash
# Installs Argo CD in the local cluster and hands it the demo's deployment, which
# is from then on the test environment (ADR 0027). The deployment that
# `just cluster-up` made is taken over as it is: Argo CD applies the same objects
# in place, and only Helm's records of them are removed. Never `helm uninstall`,
# which would delete the database. The demo's mail goes to Mailpit. It also sets
# up the rehearsal of production, which follows the version file on main and
# sends no mail. Safe to run again.
source "$(dirname "$0")/try.sh"

manifests="$SKALI_DIR/deploy/cluster/argocd"
password_file="$SKALI_CLUSTER_DIR/argocd-password"
rehearsal=skali-demo-production
version_file=deploy/production/version.yaml

# The remote's address over https: Argo CD reads the public repo without a key
public_url() {
    local url
    url="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    sed -E -e 's#^ssh://([^@/]*@)?([^:/]+)(:[0-9]+)?/#https://\2/#' \
        -e 's#^([^@/:]+@)([^:/]+):#https://\2/#' \
        -e 's#^https://[^@/]*@#https://#' <<< "$url"
}

# apply_manifest <file>: with this repo filled in
apply_manifest() {
    sed "s|@REPO_URL@|$repo_url|g" "$manifests/$1" | kube apply -f -
}

install_argocd() {
    helm_cluster upgrade --install argocd oci://ghcr.io/argoproj/argo-helm/argo-cd \
        --version "$SKALI_ARGOCD_CHART_VERSION" --namespace argocd --create-namespace \
        -f "$manifests/values.yaml" --hide-notes --wait --timeout 10m ||
        tool_failed "Argo CD" argocd
}

# True when Argo CD runs the test environment as `test` has it
test_is_deployed() {
    local application app
    argocd_owns "$name" || return 1
    application="$(argocd_application)" || return 1
    jq -e '.status.sync.status == "Synced"' <<< "$application" > /dev/null || return 1
    for app in api site; do
        kube -n "$name" rollout status "deployment/$app" --timeout=10s > /dev/null 2>&1 || return 1
    done
}

# The password Argo CD made up, into a file only the user can read: it stays off
# the screen and out of logs
save_password() {
    local password
    password="$(kube -n argocd get secret argocd-initial-admin-secret --ignore-not-found \
        -o 'jsonpath={.data.password}')"
    [[ -n "$password" ]] || return 0
    (umask 077 && base64 -d <<< "$password" > "$password_file")
}

# set_up_rehearsal <address>: hands Argo CD the project and the ApplicationSet
# that follows the version file, and says what it runs
set_up_rehearsal() {
    local release
    kube create namespace "$rehearsal" --dry-run=client -o yaml | kube apply -f -
    apply_manifest production.yaml
    grep -qxF "$rehearsal" "$installed_list" 2> /dev/null || echo "$rehearsal" >> "$installed_list"
    git -C "$REPO_DIR" fetch --quiet origin main
    # no file on main yet is no error: Argo CD waits for it
    release="$(git -C "$REPO_DIR" show "FETCH_HEAD:$version_file" 2> /dev/null | sed -n 's/^release: *//p')" || true
    if [[ -z "$release" ]]; then
        echo "the rehearsal waits: main has no $version_file yet; the first version pull request adds it"
        return
    fi
    echo "the rehearsal is $release, at https://$1; Argo CD's page shows its health"
}

up() {
    require_skali
    require_values_file "$variant" > /dev/null
    require docker k3d kubectl helm openssl curl jq git
    local repo_url address rehearsal_address commit
    repo_url="$(public_url)" || exit 1
    address="$(values_address "$name" "$(values_file "$variant")")" || exit 1
    rehearsal_address="$(values_address "$rehearsal" "$SKALI_DIR/deploy/production/values.yaml")" || exit 1

    mkdir -p "$SKALI_CLUSTER_DIR"
    chmod 700 "$SKALI_CLUSTER_DIR"
    start_cluster
    create_authority
    install_cert_manager
    install_cloudnative_pg
    # before the demo is handed over, which sends its mail there
    install_mailpit
    install_argocd

    # the project does not allow Argo CD to make a namespace
    kube create namespace "$name" --dry-run=client -o yaml | kube apply -f -
    apply_manifest project.yaml
    grep -qxF "$name" "$installed_list" 2> /dev/null || echo "$name" >> "$installed_list"

    if test_is_deployed; then
        apply_manifest application.yaml
        echo "Argo CD already has $name; 'just try' brings the latest main there."
        check_address "$name" "https://$address"
    else
        # `test` is made before Argo CD is told to follow it: it could hold an
        # older one, with images that this cluster does not have
        publish_test
        apply_manifest application.yaml
        wait_for_test
    fi
    # Argo CD has the objects now; Helm's records of them would only mislead
    kube -n "$name" delete secret -l "owner=helm,name=$name" --ignore-not-found

    set_up_rehearsal "$rehearsal_address"
    save_password
    trust_hint "https://$address"
    echo "the test environment is at https://$address"
    echo "Argo CD is at https://argocd.localhost; log in as admin, with the password in $password_file"
}

(($# == 0)) || die "usage: just argocd-up"
up
