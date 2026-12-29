#!/usr/bin/env bash
# Installs Argo CD in the local cluster and hands it the demo's deployment, which
# is from then on the test environment (ADR 0027). The deployment that
# `just cluster-up` made is taken over as it is: Argo CD applies the same objects
# in place, and only Helm's records of them are removed. Never `helm uninstall`,
# which would delete the database. The demo's mail goes to Mailpit. It also sets
# up the rehearsal of production, which follows the version file on main and
# sends no mail. In a repo on Gitea the test environment is read from there, and
# the rehearsal from the public repo with the releases. Safe to run again.
source "$(dirname "$0")/try.sh"

manifests="$SKALI_DIR/deploy/cluster/argocd"
password_file="$SKALI_CLUSTER_DIR/argocd-password"
rehearsal=skali-demo-production
version_file=deploy/production/version.yaml

# apply_manifest <file> <address>: with the repo's address filled in
apply_manifest() {
    sed "s|@REPO_URL@|$2|g" "$manifests/$1" | kube apply -f -
}

install_argocd() {
    local options=() key_folder
    if work_is_on_gitea; then
        key_folder="$(gitea_key_folder)" || exit 1
        connect_gitea
        # the key of Gitea itself, so that Argo CD knows it talks to the right one
        options=(--set-file "configs.ssh.extraHosts=$key_folder/known_hosts")
    fi
    helm_cluster upgrade --install argocd oci://ghcr.io/argoproj/argo-helm/argo-cd \
        --version "$SKALI_ARGOCD_CHART_VERSION" --namespace argocd --create-namespace \
        -f "$manifests/values.yaml" "${options[@]+"${options[@]}"}" --hide-notes --wait --timeout 10m ||
        tool_failed "Argo CD" argocd
    ! work_is_on_gitea || give_key "$key_folder"
}

# give_key <folder>: the key for the repo on Gitea, as Argo CD wants it
give_key() {
    jq -n --arg url "$(gitea_address)" --rawfile key "$1/key" '{apiVersion: "v1", kind: "Secret",
        metadata: {name: "skali-gitea", namespace: "argocd", labels: {"argocd.argoproj.io/secret-type": "repository"}},
        stringData: {type: "git", url: $url, sshPrivateKey: $key}}' | kube apply -f -
    # it reads the known hosts when it starts
    kube -n argocd rollout restart deployment/argocd-repo-server
    kube -n argocd rollout status deployment/argocd-repo-server --timeout=5m || tool_failed "Argo CD" argocd
}

# True when Argo CD runs the test environment as `test` has it
test_is_deployed() {
    local application app
    argocd_owns "$name" || return 1
    application="$(argocd_application)" || return 1
    jq -e --arg url "$test_url" '.spec.source.repoURL == $url and .status.sync.status == "Synced"' <<< "$application" > /dev/null || return 1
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
    local release from=origin
    ! work_is_on_gitea || from="$repo_url"
    kube create namespace "$rehearsal" --dry-run=client -o yaml | kube apply -f -
    grep -qxF "$rehearsal" "$installed_list" 2> /dev/null || echo "$rehearsal" >> "$installed_list"
    git -C "$REPO_DIR" fetch --quiet "$from" main
    # no file on main yet is no error: Argo CD waits for it
    local version database lost
    version="$(git -C "$REPO_DIR" show "FETCH_HEAD:$version_file" 2> /dev/null)" || true
    release="$(sed -n 's/^release: *//p' <<< "$version")"
    database="$(sed -n 's/^database: *//p' <<< "$version")"
    database="$(backed_up_database "$rehearsal" "$SKALI_DIR/deploy/production/values.yaml" \
        ${database:+--set "database.name=$database"})" || exit 1
    keep_backup_storage "${rehearsal#skali-}" "$database"
    if [[ -n "$release" ]]; then
        if lost="$(lost_database "${rehearsal#skali-}" "$database")"; then
            echo "the rehearsal is not set up:"
            echo "$lost"
            echo "Then run 'just argocd-up' again."
            return
        fi
    fi
    apply_manifest production.yaml "$repo_url"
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
    local repo_url test_url address rehearsal_address commit
    repo_url="$(public_url)" || exit 1
    test_url="$(test_address)" || exit 1
    # before anything is changed
    ! work_is_on_gitea || gitea_key_folder > /dev/null
    address="$(values_address "$name" "$(values_file "$variant")")" || exit 1
    rehearsal_address="$(values_address "$rehearsal" "$SKALI_DIR/deploy/production/values.yaml")" || exit 1

    mkdir -p "$SKALI_CLUSTER_DIR"
    chmod 700 "$SKALI_CLUSTER_DIR"
    start_cluster
    create_authority
    install_cert_manager
    install_cloudnative_pg
    install_barman_cloud
    # before the demo is handed over, which sends its mail there
    install_mailpit
    install_argocd

    # the project does not allow Argo CD to make a namespace
    kube create namespace "$name" --dry-run=client -o yaml | kube apply -f -
    apply_manifest project.yaml "$test_url"
    grep -qxF "$name" "$installed_list" 2> /dev/null || echo "$name" >> "$installed_list"

    if test_is_deployed; then
        apply_manifest application.yaml "$test_url"
        echo "Argo CD already has $name; 'just try' brings the latest main there."
        check_address "$name" "https://$address"
    else
        # `test` is made before Argo CD is told to follow it: it could hold an
        # older one, with images that this cluster does not have
        publish_test
        apply_manifest application.yaml "$test_url"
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
