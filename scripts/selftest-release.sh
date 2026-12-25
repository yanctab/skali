#!/usr/bin/env bash
# Tests `just release`, in a scratch repo with a local remote. docker, gh and
# curl are stand-ins (system boundaries); git is real. Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR
export GIT_AUTHOR_NAME=Ann GIT_AUTHOR_EMAIL=ann@club.example
export GIT_COMMITTER_NAME=Ann GIT_COMMITTER_EMAIL=ann@club.example GIT_CONFIG_GLOBAL=/dev/null
failed=0

check() { # check <name> <command...>
    local name="$1"
    shift
    if "$@" > "$tmp/output" 2>&1; then
        echo "ok   selftest: $name"
    else
        echo "FAIL selftest: $name"
        sed 's/^/     /' "$tmp/output"
        failed=$((failed + 1))
    fi
}

# A history of its own for deciding and numbering
history="$tmp/history"

# commit <message> <file...>: a commit that changes those files
commit() {
    local message="$1" file
    shift
    for file in "$@"; do
        mkdir -p "$(dirname "$history/$file")"
        echo "$message" >> "$history/$file"
        git -C "$history" add -- "$file"
    done
    git -C "$history" commit -qm "$message"
}

# released <version>: a new history, with a release at its first commit
released() {
    rm -rf "$history"
    git init -q -b main "$history"
    commit "feat: the start" backend/start
    git -C "$history" tag "$1"
}

# decides <expected> [<last release>]: what `release.sh decide` prints for the
# newest commit
decides() {
    local got
    got="$(REPO_DIR="$history" SKALI_DIR="$history" "$skali/scripts/release.sh" decide HEAD "${2-v0.3.2}")" || return 1
    [[ "$got" == "$1" ]] || { echo "decided '$got', not '$1'"; return 1; }
}

only_docs_and_tests() {
    released v0.3.2
    commit "docs: describe it" README.md docs/vision.md tiles/hello/README.md LICENSE
    commit "test: cover it" backend/crates/server/tests/login.rs tiles/games/backend/tests/fixtures/a.ics \
        tiles/games/backend/src/sync/tests.rs frontend/ui/src/cards.test.ts frontend/smoke/panel.spec.ts \
        scripts/selftest-release.sh backend/crates/testing/src/lib.rs
    decides ""
}
check "a release is not made for only documentation and tests" only_docs_and_tests

an_unknown_path_runs() {
    released v0.3.2
    commit "docs: describe it" README.md
    commit "a new thing" something/new
    [[ -n "$(REPO_DIR="$history" SKALI_DIR="$history" "$skali/scripts/release.sh" decide HEAD v0.3.2)" ]]
}
check "a path the script does not know counts as something that runs" an_unknown_path_runs

undone_is_no_change() {
    released v0.3.2
    commit "fix: a change" backend/start
    git -C "$history" revert --no-edit HEAD > /dev/null
    decides ""
}
check "what has changed is decided from the files since the last release" undone_is_no_change

already_released() {
    released v0.3.2
    decides ""
}
check "a commit that a release already contains gives no new one" already_released

first_release() {
    released v0.0.0
    decides v0.1.0 ""
}
check "the first release is v0.1.0" first_release

# gives <expected> <subject> [<body>]: the number after v0.3.2 for one commit
# that changes what runs
gives() {
    released v0.3.2
    commit "$2${3:+$'\n\n'$3}" backend/start
    decides "$1"
}
check "fix raises the last number" gives v0.3.3 "fix(games): a fault"
check "feat raises the middle one" gives v0.4.0 "feat: a thing"
check "a breaking change raises the middle one until 1.0" gives v0.4.0 "fix(api)!: another answer"
check "a footer marks a breaking change too" gives v0.4.0 "refactor: another shape" "BREAKING CHANGE: the answer"
check "chore that changes what runs raises the last number" gives v0.3.3 "chore: newer libraries"
check "refactor that changes what runs raises the last number" gives v0.3.3 "refactor(server): tidier"
check "a commit without a type raises the last number" gives v0.3.3 "Update the server"

after_one() {
    released v1.2.3
    commit "feat!: another answer" backend/start
    decides v2.0.0 v1.2.3
}
check "from 1.0 a breaking change raises the first number" after_one

the_highest_of_several() {
    released v0.3.2
    commit "fix: a fault" backend/start
    commit "feat: a thing" backend/start
    commit "fix: another fault" backend/start
    decides v0.4.0
}
check "several commits give one number, the highest raise among them" the_highest_of_several

only_what_runs_counts() {
    released v0.3.2
    commit "feat(test): a better test" backend/crates/server/tests/login.rs
    commit "fix: a fault" backend/start
    decides v0.3.3
}
check "a commit that changes only tests does not raise the number" only_what_runs_counts

# `just release` itself, as GitHub Actions runs it: every run in a fresh clone
# of the remote. A commit of the scratch repo has a package.sh that stands in
# for the image build.
source_repo="$tmp/source" origin="$tmp/origin.git" runner="$tmp/runner"
state="$tmp/state"
mkdir -p "$source_repo/scripts" "$source_repo/variants" "$tmp/bin"
cp "$skali/skali.just" "$skali/justfile" "$skali/.gitignore" "$source_repo/"
cp "$skali/scripts/lib.sh" "$skali/scripts/release.sh" "$source_repo/scripts/"
printf 'tiles = []\n' > "$source_repo/variants/demo.toml"
cat > "$source_repo/scripts/package.sh" << 'STUB'
#!/usr/bin/env bash
echo "package $1 at $(git -C "$REPO_DIR" log -1 --format=%s)" >> "$STATE/calls"
[[ ! -e "$STATE/fail-build" ]] || exit 1
echo "program=skali-demo:0123456789ab"
echo "site=skali-demo-site:ba9876543210"
STUB
chmod +x "$source_repo/scripts/package.sh"

# GitHub: the releases are folders in $STATE/releases, a commit whose CI has
# passed is a line in $STATE/passed
cat > "$tmp/bin/gh" << 'STUB'
#!/usr/bin/env bash
echo "gh $*" >> "$STATE/calls"
releases="$STATE/releases"
mkdir -p "$releases"
case "$1 $2" in
    "api "*)
        sha="${2#*commits/}"
        passed=0
        grep -qx "${sha%%/*}" "$STATE/passed" && passed=1
        jq -n --argjson passed "$passed" '{check_runs: [range($passed) |
            {app: {slug: "github-actions"}, conclusion: "success"}]}'
        ;;
    "release list")
        [[ ! -e "$STATE/fail-list" ]] || { echo "HTTP 502" >&2; exit 1; }
        for release in "$releases"/*; do
            [[ -d "$release" && ! -e "$release/draft" ]] && jq -n --arg tag "${release##*/}" '{tagName: $tag}'
        done | jq -s .
        ;;
    "release view") [[ -d "$releases/$3" ]] || { echo "release not found" >&2; exit 1; } ;;
    "release create")
        [[ ! -e "$STATE/fail-create" && ! -d "$releases/$3" ]] || exit 1
        git ls-remote --exit-code --tags origin "$3" > /dev/null || { echo "no tag $3" >&2; exit 1; }
        mkdir "$releases/$3"
        touch "$releases/$3/draft"
        while [[ $# -gt 1 ]]; do
            [[ "$1" == --notes-file ]] && cp "$2" "$STATE/notes"
            shift
        done
        ;;
    "release upload")
        [[ ! -e "$STATE/fail-attach" ]] || exit 1
        [[ -e "$releases/$3/draft" ]] || { echo "a published release's files cannot be changed" >&2; exit 1; }
        cp "$4" "$releases/$3/"
        ;;
    "release edit")
        [[ ! -e "$STATE/fail-publish" ]] || exit 1
        rm "$releases/$3/draft"
        ;;
    *) echo "unknown: gh $*" >&2; exit 1 ;;
esac
STUB
# docker: a new package is private while $STATE/private is there
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
echo "docker $*" >> "$STATE/calls"
case "$1" in
    login) cat > /dev/null && touch "${DOCKER_CONFIG:?}/config.json" ;;
    push)
        [[ ! -e "$STATE/fail-upload" ]] || exit 1
        sum="$(sha256sum <<< "${2%:*}" | cut -d ' ' -f 1)"
        echo "${2##*:}: digest: sha256:$sum size: 1"
        ;;
    pull)
        if [[ -e "$STATE/private" && ! -e "${DOCKER_CONFIG:?}/config.json" ]]; then
            echo "Error response from daemon: unauthorized" >&2
            exit 1
        fi
        ;;
    run) [[ "${*: -1}" != migrate || ! -e "$STATE/fail-migrate" ]] || exit 1 ;;
    port) echo "127.0.0.1:40000" ;;
esac
STUB
printf '#!/usr/bin/env bash\nexit 0\n' > "$tmp/bin/sleep"
cat > "$tmp/bin/curl" << 'STUB'
#!/usr/bin/env bash
echo "curl ${*: -1}" >> "$STATE/calls"
case "${*: -1}" in
    */api/healthz) [[ ! -e "$STATE/fail-healthz" ]] || exit 22 ;;
    *) if [[ -e "$STATE/fail-site" ]]; then echo "<h1>Welcome to nginx!</h1>"; else echo '<div id="root"></div>'; fi ;;
esac
STUB
chmod +x "$tmp/bin/"*

# to_main: the remote's main becomes what the scratch repo has
to_main() {
    git -C "$origin" fetch -q "$source_repo" main:main
}

# merge <message> [<file>]: a commit on the remote's main, whose CI passes
merge() {
    local file="${2:-backend/code}"
    mkdir -p "$(dirname "$source_repo/$file")"
    echo "$1" >> "$source_repo/$file"
    git -C "$source_repo" add -A
    git -C "$source_repo" commit -qm "$1"
    to_main
    git -C "$source_repo" rev-parse HEAD >> "$state/passed"
}

# A remote with one commit, and no release yet
fresh() {
    rm -rf "$source_repo/.git" "$source_repo/backend" "$origin" "$state" "$runner"
    mkdir -p "$state"
    git init -q -b main "$source_repo"
    git -C "$source_repo" add -A
    git -C "$source_repo" commit -qm "feat: the start"
    git clone -q --bare "$source_repo" "$origin"
    git -C "$source_repo" rev-parse HEAD > "$state/passed"
}

# release_in <repo> [<variable>=<value>...]: `just release` there
release_in() {
    local folder="$1"
    shift
    env STATE="$state" PATH="$tmp/bin:$PATH" GITHUB_REPOSITORY=Club/skali GH_TOKEN=token GITHUB_ACTOR=ann "$@" \
        just --justfile "$folder/justfile" --working-directory "$folder" release
}

# the release job
release() {
    rm -rf "$runner"
    git clone -q "$origin" "$runner" || return 1
    release_in "$runner"
}

released_tags() { git -C "$origin" tag --list | paste -sd ' '; }
published() {
    local release
    for release in "$state"/releases/*; do
        [[ -d "$release" && ! -e "$release/draft" ]] && echo "${release##*/}"
    done | paste -sd ' '
}
# the steps of a run, one word each, in the order they were taken
steps() {
    sed -nE 's/^package .*/build/p; s/^docker push .*/upload/p; s/^docker pull .*/check/p;
        s/^gh release create .*/draft/p; s/^gh release upload .*/attach/p;
        s/^gh release edit .*/publish/p' "$state/calls" | uniq | paste -sd ' '
}

makes_the_first_release() {
    fresh
    release || return 1
    [[ "$(released_tags)" == v0.1.0 && "$(published)" == v0.1.0 ]] ||
        { echo "tags '$(released_tags)', releases '$(published)'"; return 1; }
    [[ "$(git -C "$origin" rev-parse v0.1.0)" == "$(git -C "$origin" rev-parse main)" ]] || { echo "another commit"; return 1; }
}
check "just release makes a release and its tag" makes_the_first_release
takes_the_steps_in_order() {
    [[ "$(steps)" == "build upload check draft attach publish" ]] || { steps; return 1; }
}
check "the steps are build, upload, check, release: the tag is there before the draft" takes_the_steps_in_order
has_the_digests() {
    local file="$state/releases/v0.1.0/images.yaml" image
    for image in skali-demo skali-demo-site; do
        grep -qE "ghcr.io/club/$image@sha256:[0-9a-f]{64}\"$" "$file" || { cat "$file"; return 1; }
    done
}
check "the release has a file with the digests of both images" has_the_digests

# stops <step> <steps taken>: a run in which the step fails stops there
stops() {
    fresh
    touch "$state/fail-$1"
    ! release || { echo "succeeded"; return 1; }
    [[ "$(steps)" == "$2" && -z "$(published)" ]] || { echo "steps: $(steps); releases: $(published)"; return 1; }
}
check "a failed build stops the rest" stops build "build"
check "a failed upload stops the rest" stops upload "build upload"
no_tag_after() { # no_tag_after <step>
    stops "$1" "build upload check" && [[ -z "$(released_tags)" ]] || { echo "tags: $(released_tags)"; return 1; }
}
check "a failed migration of an empty database leaves no tag and no release" no_tag_after migrate
check "a program that does not answer on /api/healthz leaves no tag" no_tag_after healthz
check "a site without the start page leaves no tag" no_tag_after site

stops_on_a_private_package() {
    fresh
    touch "$state/private"
    ! release > "$tmp/run" 2>&1 || { echo "succeeded"; return 1; }
    [[ -z "$(released_tags)$(published)" && ! -d "$state/releases/v0.1.0" ]] || { echo "something was released"; return 1; }
    grep -q 'public' "$tmp/run" && grep -q 'https://github.com/orgs/Club/packages/container/skali-demo/settings' "$tmp/run" &&
        grep -q 'skali-demo-site/settings' "$tmp/run" && grep -q 'run this job again' "$tmp/run" || { cat "$tmp/run"; return 1; }
}
check "a private package stops at the check, and says what a person has to do" stops_on_a_private_package

# continues <step>: a run stopped at the step is continued by running it again
continues() {
    fresh
    touch "$state/fail-$1"
    ! release || { echo "succeeded"; return 1; }
    [[ "$(released_tags)" == v0.1.0 ]] || { echo "no tag was made"; return 1; }
    rm "$state/fail-$1"
    release || return 1
    [[ "$(released_tags)" == v0.1.0 && "$(published)" == v0.1.0 && "$(ls "$state/releases")" == v0.1.0 &&
        -f "$state/releases/v0.1.0/images.yaml" ]] || { echo "tags $(released_tags), releases $(published)"; return 1; }
}
check "running again after the tag was made continues the release" continues create
check "running again with a draft that lacks its file continues it" continues attach
check "running again with a draft that is not published continues it" continues publish

finishes_the_stopped_one_first() {
    fresh
    touch "$state/fail-publish"
    ! release || return 1
    rm "$state/fail-publish"
    merge "fix: a fault"
    release || return 1
    [[ "$(published)" == "v0.1.0 v0.1.1" ]] || { echo "releases $(published)"; return 1; }
}
check "a stopped release is finished before the newer one is made" finishes_the_stopped_one_first

nothing_twice() {
    fresh
    release || return 1
    : > "$state/calls"
    release || return 1
    [[ -z "$(steps)" && "$(published)" == v0.1.0 ]] || { steps; return 1; }
}
check "running again for a released commit does nothing" nothing_twice

one_for_several_merges() {
    fresh
    release || return 1
    merge "fix: the first"
    merge "feat: the second"
    merge "docs: the third" README.md
    release || return 1
    [[ "$(published)" == "v0.1.0 v0.2.0" && "$(git -C "$origin" rev-parse v0.2.0)" == "$(git -C "$origin" rev-parse main)" ]] ||
        { echo "releases $(published)"; return 1; }
    grep -q 'fix: the first' "$state/notes" && grep -q 'feat: the second' "$state/notes" &&
        ! grep -q 'the start' "$state/notes" || { cat "$state/notes"; return 1; }
}
check "several merges give one release, for the newest, that lists all of them" one_for_several_merges

# the run of an older commit's CI may be the last to finish
newest_that_passed() {
    fresh
    release || return 1
    merge "fix: passed"
    merge "fix: not yet passed"
    sed -i '$d' "$state/passed"
    release || return 1
    [[ "$(git -C "$origin" rev-parse v0.1.1)" == "$(git -C "$origin" rev-parse main~1)" ]] &&
        grep -q '^package demo at fix: passed$' "$state/calls" || { cat "$state/calls"; return 1; }
}
check "the release is of the newest commit that has passed CI, built from that commit" newest_that_passed

stops_without_the_list_of_releases() {
    fresh
    release || return 1
    merge "fix: a fault"
    : > "$state/calls"
    touch "$state/fail-list"
    ! release || { echo "succeeded"; return 1; }
    [[ -z "$(steps)" && "$(released_tags)" == v0.1.0 ]] || { echo "steps: $(steps); tags: $(released_tags)"; return 1; }
}
check "without GitHub's list of releases nothing is done" stops_without_the_list_of_releases

refuses_outside_the_job() {
    fresh
    ! release_in "$source_repo" GITHUB_REPOSITORY= GH_TOKEN= > "$tmp/run" 2>&1 &&
        grep -q "release job" "$tmp/run" && [[ ! -e "$state/calls" ]] || { cat "$tmp/run"; return 1; }
}
check "just release outside the release job says so and does nothing" refuses_outside_the_job

if ((failed)); then
    echo "$failed selftest check(s) failed."
    exit 1
fi
