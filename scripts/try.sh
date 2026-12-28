#!/usr/bin/env bash
# The test environment: the demo's deployment, which Argo CD keeps as the branch
# `test` has it (ADR 0027).
#
#   try.sh [--recreate-database] [<number>...]
#                          make `test` the latest main, with those pull requests
#                          merged on top and images built here, and wait for it
#
# argocd.sh sources this file for the same steps.
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/cluster-lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/gitea-lib.sh"

variant=demo
name=skali-demo
# `test` is built in a clone of its own, always this one, so that the image
# build's cache is reused and the working copy is left alone
test_folder="$SKALI_CLUSTER_DIR/test"
test_images=examples/demo/test-images.yaml
# the numbers of the pull requests to put on top of main
pulls=()
# set by `just try`: what to do about the test database, see check_database
database_check=""
recreate_database=""

require_skali() {
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] ||
        die "only skali itself has a test environment; here 'just cluster-up <variant>' deploys"
}

# Where Argo CD reads the rehearsal: a public repo, over https and without a key
public_url() {
    local url
    if work_is_on_gitea; then
        releases_url
        return
    fi
    url="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    sed -E -e 's#^ssh://([^@/]*@)?([^:/]+)(:[0-9]+)?/#https://\2/#' \
        -e 's#^([^@/:]+@)([^:/]+):#https://\2/#' \
        -e 's#^https://[^@/]*@#https://#' <<< "$url"
}

# Where Argo CD reads the branch `test`
test_address() {
    if work_is_on_gitea; then gitea_address; else public_url; fi
}

# Makes test_folder a clone of this repo's remote, at its latest main
checkout_main() {
    local url push_url
    url="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    push_url="$(git -C "$REPO_DIR" remote get-url --push origin)"
    [[ -d "$test_folder/.git" ]] || git clone --quiet "$url" "$test_folder"
    git -C "$test_folder" remote set-url origin "$url"
    git -C "$test_folder" remote set-url --push origin "$push_url"
    git -C "$test_folder" fetch --quiet origin main
    git -C "$test_folder" checkout --quiet --force --detach FETCH_HEAD
    git -C "$test_folder" clean --quiet -fdx
}

# Prints the pull requests as "#487, #490"
pull_names() {
    local names
    names="$(printf ', #%s' "${pulls[@]}")"
    echo "${names:2}"
}

# pull_facts <number> <address of the repo>: its state, and whether it is a fork's
pull_facts() {
    if ! work_is_on_gitea; then
        gh pr view "$1" --repo "$2" --json state,isCrossRepository
        return
    fi
    local pull
    pull="$(gitea_api "repos/$(gitea_repo)/pulls/$1")" || return 1
    jq '{state: (if .merged then "MERGED" else .state | ascii_upcase end),
        isCrossRepository: (.head.repo_id != .base.repo_id)}' <<< "$pull"
}

# Ends when one of the pull requests may not be tried: its code is built and run
# here. Only the facts about it are read, none of its content.
check_pulls() {
    local number url facts errors why where=GitHub
    ! work_is_on_gitea || where=Gitea
    url="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    for number in "${pulls[@]}"; do
        [[ "$number" =~ ^[0-9]+$ ]] || die "'$number' is not the number of a pull request"
        # apart from the answer: gh writes hints to stderr also when all is well
        errors="$(mktemp)"
        if ! facts="$(pull_facts "$number" "$url" 2> "$errors")"; then
            why="$(cat "$errors")"
            rm -f "$errors"
            [[ "$why" != *"Could not resolve to a PullRequest"* && "$why" != *"404"* ]] || die "there is no pull request #$number"
            die "$where could not be asked about pull request #$number: $why"
        fi
        rm -f "$errors"
        case "$(jq -r .state <<< "$facts")" in
            OPEN) ;;
            MERGED) die "pull request #$number is already merged" ;;
            CLOSED) die "pull request #$number is closed" ;;
            *) die "pull request #$number is not open" ;;
        esac
        jq -e '.isCrossRepository == false' <<< "$facts" > /dev/null ||
            die "pull request #$number comes from a fork: only branches of this repo are tried"
    done
}

# Merges the pull requests, in the order given, into what test_folder has
merge_pulls() {
    local number output files onto="main"
    for number in "${pulls[@]}"; do
        git -C "$test_folder" fetch --quiet origin "refs/pull/$number/head"
        if ! output="$(git -C "$test_folder" merge --quiet --no-ff \
            -m "Merge pull request #$number into test" FETCH_HEAD 2>&1)"; then
            files="$(git -C "$test_folder" diff --name-only --diff-filter=U | paste -sd ' ')"
            [[ -n "$files" ]] || die "pull request #$number could not be merged: $output"
            die "pull request #$number conflicts with $onto, test is left as it was; in: $files"
        fi
        onto+=" and #$number"
    done
}

# database_query <pod> <sql>: asks the test database, rows with spaces between
database_query() {
    kube -n "$name" exec "$1" -c postgres --request-timeout=30s -- \
        psql -d skali -qXtA -F ' ' -v ON_ERROR_STOP=1 -c "$2"
}

# Ends when the new content, the image `program`, cannot start on the test
# database: skali refuses one with a migration that the build lacks, or whose
# checksum differs. A module that the build does not have at all is left alone.
check_database() {
    local unreadable="the test database could not be read, see above; 'just status $variant' shows more"
    local pod table applied described misfits
    pod="$(kube -n "$name" get cluster.postgresql.cnpg.io database --ignore-not-found \
        -o 'jsonpath={.status.currentPrimary}' --request-timeout=10s)" || die "$unreadable"
    # no database yet, so nothing that could be in the way
    [[ -n "$pod" ]] || return 0
    table="$(database_query "$pod" "SELECT to_regclass('skali.migration_history')")" || die "$unreadable"
    [[ -n "$table" ]] || return 0
    applied="$(database_query "$pod" \
        "SELECT module, version, checksum FROM skali.migration_history ORDER BY module, version")" ||
        die "$unreadable"
    described="$(docker run --rm "$program" describe --json)" ||
        die "the new program could not list its migrations, see above"
    misfits="$(jq -r --arg applied "$applied" '
        ([{id: "skali", migrations}] + .modules
            | map({key: .id, value: (.migrations | map({key: "\(.version)", value: .checksum}) | from_entries)})
            | from_entries) as $content
        | $applied | split("\n")[] | select(. != "") | split(" ") as [$module, $version, $checksum]
        | $content[$module] | select(. != null) | select(.[$version] != $checksum)
        | "  \($module): migration \($version), " +
            if has($version) then "whose content has changed" else "which the new content lacks" end
    ' <<< "$described")" || die "the migrations could not be compared"
    [[ -z "$misfits" ]] || die "the test database does not fit the new content, test is left as it was:
$misfits
'just try --recreate-database${pulls[*]:+ ${pulls[*]}}' deletes the test database and starts from an empty one"
}

# Deletes the test environment's database, and no other; Argo CD makes it again,
# as `test` has it, and the program is started again to migrate it
recreate_test_database() {
    local database=cluster.postgresql.cnpg.io deadline=$((SECONDS + 300))
    echo "deleting the test database"
    # foreground: its storage is gone before a new one can take the name
    kube -n "$name" delete "$database" database --ignore-not-found --cascade=foreground --timeout=5m ||
        deployment_failed "the test database could not be deleted"
    echo "waiting for Argo CD to make an empty one"
    until [[ -n "$(kube -n "$name" get "$database" database --ignore-not-found -o name --request-timeout=10s)" ]]; do
        ((SECONDS < deadline)) || deployment_failed "Argo CD has not made the test database again"
        sleep 3
    done
    kube -n "$name" wait --for=condition=Ready "$database/database" --timeout=10m ||
        deployment_failed "the new test database is not ready"
    # also when the images are the same as before, and with the new password
    kube -n "$name" delete pod -l app.kubernetes.io/name=api --ignore-not-found
}

# Makes `test` the latest main and one commit that names the images built from
# it here; sets `commit`. `test` is pushed last, when all else has worked.
publish_test() {
    local main what program site
    checkout_main
    main="$(git -C "$test_folder" rev-parse --short HEAD)"
    merge_pulls
    what="main at $main"
    if ((${#pulls[@]})); then
        what+=" with $(pull_names)"
    fi
    address="$(SKALI_DIR="$test_folder" values_address "$name" "$test_folder/examples/$variant/values.yaml")" || exit 1
    build_and_load "$test_folder" "$test_folder" "$variant"
    [[ -z "$database_check" ]] || check_database
    cat > "$test_folder/$test_images" << YAML
# Written by 'just try', only on the branch test: the images it built
images:
  program: "$program"
  site: "$site"
YAML
    git -C "$test_folder" add --force "$test_images"
    git -C "$test_folder" commit --quiet -m "test: $what" -m "$program"$'\n'"$site"
    commit="$(git -C "$test_folder" rev-parse HEAD)"
    # test is rebuilt every time, and the only branch that is ever forced
    git -C "$test_folder" push --quiet --no-follow-tags origin +HEAD:refs/heads/test
}

# argocd_application: the test environment's Application, as JSON
argocd_application() {
    kube -n argocd get application.argoproj.io "$name" -o json --request-timeout=10s
}

# Waits until Argo CD has deployed `commit`, and checks the address
wait_for_test() {
    local application="" deadline=$((SECONDS + 600))
    # shown by every failure from here on, see install_failed
    local hint="Argo CD's page shows the test environment too: https://argocd.localhost"
    # look at once, not at the next round
    kube -n argocd annotate application.argoproj.io "$name" argocd.argoproj.io/refresh=normal --overwrite > /dev/null
    echo "waiting for Argo CD to deploy ${commit:0:7}"
    while true; do
        application="$(argocd_application 2> /dev/null)" || application=""
        jq -e --arg commit "$commit" '.status.sync.revision == $commit and .status.sync.status == "Synced"
            and .status.operationState.phase != "Running"' <<< "${application:-null}" > /dev/null && break
        if ((SECONDS >= deadline)); then
            jq -r '.status.conditions[]?.message, .status.operationState.message // empty' \
                <<< "${application:-null}" >&2 || true
            deployment_failed "Argo CD has not deployed $commit"
        fi
        sleep 3
    done
    [[ -z "$recreate_database" ]] || recreate_test_database
    local app
    for app in api site; do
        kube -n "$name" rollout status "deployment/$app" --timeout=10m ||
            deployment_failed "$app of $commit does not start"
    done
    check_address "$name" "https://$address"
}

try() {
    require_skali
    require docker k3d kubectl helm curl jq git
    [[ "$(cluster_state)" == running ]] ||
        die "the local cluster does not run: run 'just argocd-up'"
    argocd_owns "$name" || die "Argo CD does not have the test environment: run 'just argocd-up'"
    local address commit test_url
    test_url="$(test_address)" || exit 1
    argocd_application | jq -e --arg url "$test_url" '.spec.source.repoURL == $url' > /dev/null ||
        die "Argo CD reads the test environment from another repo than $test_url: run 'just argocd-up'"
    ! work_is_on_gitea || connect_gitea
    if ((${#pulls[@]})); then
        if work_is_on_gitea; then require gt; else require gh; fi
        check_pulls
    fi
    [[ -n "$recreate_database" ]] || database_check=1
    publish_test
    wait_for_test
    trust_hint "https://$address"
    local what="main"
    if ((${#pulls[@]})); then
        what+=" with $(pull_names)"
    fi
    echo "the test environment, $what with the images built here, is at https://$address"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
    for argument in "$@"; do
        case "$argument" in
            --recreate-database) recreate_database=1 ;;
            *) pulls+=("$argument") ;;
        esac
    done
    try
fi
