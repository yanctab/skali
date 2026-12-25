#!/usr/bin/env bash
# The test environment: the demo's deployment, which Argo CD keeps as the branch
# `test` has it (ADR 0027).
#
#   try.sh [<number>...]   make `test` the latest main, with those pull requests
#                          merged on top and images built here, and wait for it
#
# argocd.sh sources this file for the same steps.
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/cluster-lib.sh"

variant=demo
name=skali-demo
# `test` is built in a clone of its own, always this one, so that the image
# build's cache is reused and the working copy is left alone
test_folder="$SKALI_CLUSTER_DIR/test"
test_images=examples/demo/test-images.yaml
# the numbers of the pull requests to put on top of main
pulls=()

require_skali() {
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] ||
        die "only skali itself has a test environment; here 'just cluster-up <variant>' deploys"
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

# Ends when one of the pull requests may not be tried: its code is built and run
# here. Only GitHub's facts about it are read, none of its content.
check_pulls() {
    local number url facts errors why
    url="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    for number in "${pulls[@]}"; do
        [[ "$number" =~ ^[0-9]+$ ]] || die "'$number' is not the number of a pull request"
        # apart from the answer: gh writes hints to stderr also when all is well
        errors="$(mktemp)"
        if ! facts="$(gh pr view "$number" --repo "$url" --json state,isCrossRepository 2> "$errors")"; then
            why="$(cat "$errors")"
            rm -f "$errors"
            [[ "$why" != *"Could not resolve to a PullRequest"* ]] || die "there is no pull request #$number"
            die "GitHub could not be asked about pull request #$number: $why"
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
    local address commit
    if ((${#pulls[@]})); then
        require gh
        check_pulls
    fi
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
    pulls=("$@")
    try
fi
