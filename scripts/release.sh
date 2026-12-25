#!/usr/bin/env bash
# skali's releases (ADR 0027): the demo's two images in GHCR and a GitHub
# Release with its tag, and the pull request that moves production to it. Run by
# CI's release job, after CI has passed on main.
#
#   release.sh             the whole of it, in this order: decide, number, build,
#                          upload, check, tag and release, and the version pull
#                          request. A failed step stops the rest; running it
#                          again continues a stopped run.
#   release.sh decide <commit> [<last release tag>]
#                  print the number the commit would be released as, or nothing
#                  when what runs has not changed since the last release
#   release.sh start <program image> <site image>
#                  start both and see that they answer
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/version-lib.sh"

# The paths, one a line, that hold only documentation or tests, and the version
# file, which only says which release runs. Every other path counts as something
# that runs.
documentation_and_tests=(
    '\.md$'
    '^docs/'
    '^(LICENSE|NOTICE)$'
    '^(backend/crates/[^/]+|tiles/[^/]+/backend)/tests/'
    '/src/(.*/)?tests\.rs$'
    '\.(test|spec)\.(js|ts|tsx)$'
    '^frontend/smoke/'
    '^backend/crates/testing/'
    '^scripts/(selftest[a-z-]*|test|chart-test|smoke|contract-[a-z-]*)\.sh$'
    "^${version_file//./\\.}\$"
)

# Of the changed paths on stdin, those that run
running_paths() {
    local patterns
    patterns="$(IFS='|'; echo "${documentation_and_tests[*]}")"
    grep -vE "$patterns" || true
}

# commit_raise <commit>: 2 for a breaking change, 1 for feat, 0 for all else
commit_raise() {
    local subject body
    subject="$(git -C "$REPO_DIR" log -1 --format=%s "$1")"
    body="$(git -C "$REPO_DIR" log -1 --format=%b "$1")"
    if [[ "$subject" =~ ^[a-z]+(\([^\)]*\))?!: ]] || grep -qE '^BREAKING[ -]CHANGE: ' <<< "$body"; then
        echo 2
    elif [[ "$subject" =~ ^feat(\([^\)]*\))?: ]]; then
        echo 1
    else
        echo 0
    fi
}

# decide <commit> [<last release tag>]
decide() {
    local commit="$1" last="${2:-}" changed each raise=0 this
    [[ -n "$last" ]] || { echo v0.1.0; return 0; }
    changed="$(git -C "$REPO_DIR" diff --name-only --no-renames "$last" "$commit" | running_paths)"
    [[ -n "$changed" ]] || return 0
    for each in $(git -C "$REPO_DIR" rev-list "$last..$commit"); do
        # only a commit that changes what runs says anything about the number
        [[ -n "$(git -C "$REPO_DIR" diff-tree --no-commit-id --name-only --no-renames -r "$each" | running_paths)" ]] ||
            continue
        this="$(commit_raise "$each")"
        ((this <= raise)) || raise=$this
    done
    local major minor patch
    IFS=. read -r major minor patch <<< "${last#v}"
    if ((raise == 2 && major > 0)); then
        echo "v$((major + 1)).0.0"
    elif ((raise > 0)); then
        echo "v$major.$((minor + 1)).0"
    else
        echo "v$major.$minor.$((patch + 1))"
    fi
}

variant=demo

# The highest published release, or nothing
last_release() {
    local all
    all="$(releases)" || exit 1
    tail -n 1 <<< "$all"
}

# unfinished_release <last>: the tag of a run that stopped after it made it
unfinished_release() {
    local tag
    tag="$(git -C "$REPO_DIR" tag --list 'v*' --merged origin/main | sort -V | tail -n 1)"
    [[ -n "$tag" && "$tag" != "$1" && "$(printf '%s\n' "$1" "$tag" | sort -V | tail -n 1)" == "$tag" ]] || return 0
    echo "$tag"
}

# True when the CI job `check` has passed for the commit
ci_passed() {
    local runs
    runs="$(gh api "repos/$GITHUB_REPOSITORY/commits/$1/check-runs?check_name=check")" ||
        die "GitHub could not be asked about the CI of $1"
    jq -e '[.check_runs[] | select(.app.slug == "github-actions" and .conclusion == "success")] | length > 0' \
        <<< "$runs" > /dev/null
}

# newest_passed <last>: the newest commit on main after the last release for
# which CI has passed; nothing when there is none. The order in which CI runs
# finish does not matter.
newest_passed() {
    local commit commits
    commits="$(git -C "$REPO_DIR" rev-list --first-parent --max-count=100 "${1:+$1..}origin/main")"
    for commit in $commits; do
        if ci_passed "$commit"; then
            echo "$commit"
            return 0
        fi
    done
}

# build <commit>: builds the images of that commit, in a worktree of its own;
# prints the lines of package.sh
build() {
    local folder="$REPO_DIR/.skali/release"
    git -C "$REPO_DIR" worktree remove --force "$folder" 2> /dev/null || true
    git -C "$REPO_DIR" worktree add --quiet --force --detach "$folder" "$1" >&2
    REPO_DIR="$folder" SKALI_DIR="$folder" INVOCATION_DIR="$folder" "$folder/scripts/package.sh" "$variant"
}

# upload <image> <name> <version>: uploads the image to GHCR and prints its
# full name by digest
upload() {
    local full output digest
    full="ghcr.io/${GITHUB_REPOSITORY_OWNER,,}/$2"
    docker tag "$1" "$full:$3"
    output="$(docker push "$full:$3")" || die "the upload of $full failed"
    digest="$(grep -oE 'digest: sha256:[0-9a-f]{64}' <<< "$output" | tail -n 1)"
    [[ -n "$digest" ]] || die "docker push did not name the digest of $full"
    echo "$full@${digest#digest: }"
}

# fetch <image by digest>...: gets them anew, without a login
fetch() {
    local anonymous image name why failed=()
    anonymous="$(mktemp -d)"
    for image in "$@"; do
        # what is here already would not be asked for again
        docker image rm "$image" > /dev/null 2>&1 || true
        if ! why="$(DOCKER_CONFIG="$anonymous" docker pull --quiet "$image" 2>&1)"; then
            failed+=("$image: $why")
        fi
    done
    rm -rf "$anonymous"
    ((${#failed[@]})) || return 0
    local pages=""
    for image in "$@"; do
        name="${image%@*}"
        pages+="
  https://github.com/orgs/$GITHUB_REPOSITORY_OWNER/packages/container/${name##*/}/settings"
    done
    die "the images cannot be fetched without a login, so nothing was tagged or released:
$(printf '  %s\n' "${failed[@]}")
GitHub makes a new package private. A person has to make both public, once:
open each of these, choose 'Change visibility' and then 'Public':$pages
Then run this job again ('Re-run failed jobs')."
}

# start <program image> <site image>: the program migrates an empty database
# and answers on /api/healthz, and the site shows the start page
start() (
    run="skali-release-$$"
    database="postgres://postgres:skali@$run-db:5432/skali"
    settings=(--network "$run" -e "SKALI_DATABASE_URL=$database" -e SKALI_ADDR=0.0.0.0:8080
        -e SKALI_PUBLIC_URL=https://release.localhost -e SKALI_ENVIRONMENT=production)
    clean_up() {
        docker rm --force --volumes "$run-db" "$run-api" "$run-site" > /dev/null 2>&1 || true
        docker network rm "$run" > /dev/null 2>&1 || true
    }
    trap clean_up EXIT
    failed() { # failed <container> <message>
        docker logs "$1" >&2 || true
        die "$2"
    }
    # answers <container> <path> <text>: waits for an answer with that text
    answers() {
        local address answer
        address="$(docker port "$1" 8080 | head -n 1)"
        for _ in $(seq 1 60); do
            answer="$(curl -fsS --max-time 5 "http://$address$2" 2> /dev/null)" && [[ "$answer" == *"$3"* ]] &&
                return 0
            sleep 1
        done
        return 1
    }
    docker network create "$run" > /dev/null
    docker run -d --name "$run-db" --network "$run" -e POSTGRES_PASSWORD=skali -e POSTGRES_DB=skali \
        "postgres:$SKALI_POSTGRES_MAJOR" > /dev/null
    # over TCP: the server that sets up the database listens on its socket only
    for _ in $(seq 1 60); do
        docker exec "$run-db" pg_isready -h 127.0.0.1 -U postgres -q && break
        sleep 1
    done
    docker run --rm "${settings[@]}" "$1" migrate >&2 || die "the program did not migrate an empty database"
    docker run -d --name "$run-api" -p 127.0.0.1::8080 "${settings[@]}" "$1" serve > /dev/null
    answers "$run-api" /api/healthz "" || failed "$run-api" "the program does not answer on /api/healthz"
    docker run -d --name "$run-site" -p 127.0.0.1::8080 "$2" > /dev/null
    answers "$run-site" / 'id="root"' || failed "$run-site" "the site does not show the start page"
)

# notes <version> <commit> <last>: what is new since the last release
notes() {
    if [[ -z "$3" ]]; then
        echo "The first release of skali."
        return
    fi
    echo "Changes since $3:"
    echo
    git -C "$REPO_DIR" log --first-parent --format='- %s' "$3..$2"
}

# publish <version> <commit> <last> <folder with the digests' file>: the tag,
# then the release, which gets its file while it is a draft
publish() {
    local version="$1"
    if ! git -C "$REPO_DIR" rev-parse --quiet --verify "refs/tags/$version" > /dev/null; then
        git -C "$REPO_DIR" tag "$version" "$2"
    fi
    git -C "$REPO_DIR" push --quiet origin "refs/tags/$version"
    if ! gh release view "$version" --repo "$GITHUB_REPOSITORY" > /dev/null 2>&1; then
        notes "$1" "$2" "$3" > "$4/notes.md"
        gh release create "$version" --repo "$GITHUB_REPOSITORY" --draft --verify-tag \
            --title "$version" --notes-file "$4/notes.md" > /dev/null
    fi
    gh release upload "$version" "$4/$digests" --repo "$GITHUB_REPOSITORY" --clobber
    gh release edit "$version" --repo "$GITHUB_REPOSITORY" --draft=false --latest > /dev/null
}

# release_as <version> <commit> <last>: build, upload, check, tag and release
release_as() (
    version="$1" commit="$2"
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    echo "releasing ${commit:0:7} as $version"
    built="$(build "$commit")" || die "the build failed"
    # a login of this run's own, which the check does without
    export DOCKER_CONFIG="$work/docker"
    mkdir "$DOCKER_CONFIG"
    docker login ghcr.io --username "${GITHUB_ACTOR:-release}" --password-stdin <<< "$GH_TOKEN" > /dev/null ||
        die "the login to ghcr.io failed"
    program="$(upload "$(sed -n 's/^program=//p' <<< "$built")" "skali-$variant" "$version")" || exit 1
    site="$(upload "$(sed -n 's/^site=//p' <<< "$built")" "skali-$variant-site" "$version")" || exit 1
    fetch "$program" "$site"
    start "$program" "$site"
    cat > "$work/$digests" << YAML
images:
  program: "$program"
  site: "$site"
YAML
    publish "$version" "$commit" "$3" "$work"
    echo "released $version"
)

# Opens the one pull request that moves production to the newest release, or
# brings it up to date; merging it is what deploys
version_pull_request() (
    newest="$(last_release)"
    [[ -n "$newest" ]] || return 0
    git -C "$REPO_DIR" fetch --quiet --tags origin main
    production="$(production_release)"
    # never back: a person may have moved production on, or an older run be late
    [[ -z "$production" ]] || is_newer "$newest" "$production" || return 0

    title="$(version_title "$newest")"
    pulls="$(version_pulls)" || exit 1
    # one that was merged or closed for this release was not missing
    ! jq -e --arg title "$title" 'any(.[]; .state != "OPEN" and .title == $title)' <<< "$pulls" > /dev/null ||
        return 0
    open="$(open_pull "$pulls")"
    [[ -z "$open" ]] || ! is_newer "$(jq -r '.title | split(" ") | last' <<< "$open")" "$newest" || return 0
    # a version chosen by hand (deploy.sh) stays until there is a newer release
    ! jq -e --arg kept "$(replaced_after "$newest")" '.body | contains($kept)' <<< "${open:-null}" > /dev/null 2>&1 ||
        return 0

    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    write_version_file "$newest" "$work"
    version_text "$newest" "$production" "$work" > "$work/text.md" || die "the text could not be written"
    ! says "$open" "$title" "$work" || return 0

    export GIT_AUTHOR_NAME='github-actions[bot]' GIT_COMMITTER_NAME='github-actions[bot]'
    export GIT_AUTHOR_EMAIL='41898282+github-actions[bot]@users.noreply.github.com'
    export GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"
    propose "$title" "$work" "$open" ". If GitHub says that Actions may not create pull
requests: switch on 'Allow GitHub Actions to create and approve pull requests' in the organization's and
in the repo's Actions settings. Then run this job again ('Re-run failed jobs')." > /dev/null || exit 1
    echo "the version pull request moves production to $newest"
)

release() {
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] || die "only skali itself has releases; a variant repo has none yet"
    [[ -n "${GITHUB_REPOSITORY:-}" && -n "${GH_TOKEN:-}" ]] ||
        die "releases are made by CI's release job, after CI has passed on main; there is nothing to run by hand"
    GITHUB_REPOSITORY_OWNER="${GITHUB_REPOSITORY%%/*}"
    require git gh jq docker curl
    git -C "$REPO_DIR" fetch --quiet --tags origin main
    local last unfinished commit version
    last="$(last_release)"
    unfinished="$(unfinished_release "$last")"
    if [[ -n "$unfinished" ]]; then
        release_as "$unfinished" "$(git -C "$REPO_DIR" rev-parse "$unfinished^{commit}")" "$last"
        last="$unfinished"
    fi
    commit="$(newest_passed "$last")"
    [[ -z "$commit" ]] || version="$(decide "$commit" "$last")"
    if [[ -z "${version:-}" ]]; then
        echo "no release: nothing that runs has changed since ${last:-the start}"
    else
        release_as "$version" "$commit" "$last"
    fi
    # the last step, also when an earlier run stopped just before it
    version_pull_request
}

case "${1:-}" in
    "") release ;;
    decide) decide "$2" "${3:-}" ;;
    start) start "$2" "$3" ;;
    *) die "usage: release.sh [decide <commit> [<last release tag>] | start <program image> <site image>]" ;;
esac
