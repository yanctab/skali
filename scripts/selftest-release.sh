#!/usr/bin/env bash
# Tests `just release` and `just deploy`, in a scratch repo with a local remote. docker, gh and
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
    commit "test: cover it" backend/crates/server/tests/login.rs tiles/calendar/backend/tests/fixtures/a.ics \
        tiles/calendar/backend/src/sync/tests.rs frontend/ui/src/cards.test.ts frontend/smoke/panel.spec.ts \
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

version_file_is_no_release() {
    released v0.3.2
    commit "chore(release): production to v0.3.2" deploy/production/version.yaml
    decides ""
}
check "a change of only the version file makes no release" version_file_is_no_release

other_settings_of_production_are() {
    released v0.3.2
    commit "fix: another setting" deploy/production/values.yaml
    decides v0.3.3
}
check "a change of production's other values makes one" other_settings_of_production_are

# `just release` itself, as GitHub Actions runs it: every run in a fresh clone
# of the remote. A commit of the scratch repo has a package.sh that stands in
# for the image build.
source_repo="$tmp/source" origin="$tmp/origin.git" runner="$tmp/runner"
state="$tmp/state"
mkdir -p "$source_repo/scripts" "$source_repo/variants" "$tmp/bin"
cp "$skali/skali.just" "$skali/justfile" "$skali/.gitignore" "$source_repo/"
cp "$skali/scripts/"{lib,release,deploy,version-lib,gitea-lib}.sh "$source_repo/scripts/"
printf '{"tiles": []}\n' > "$source_repo/variants/demo.json"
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
pulls="$STATE/pulls"
mkdir -p "$pulls"
# field <name> <argument...>: the value that follows the option
field() {
    local name="$1"
    shift
    while [[ $# -gt 1 ]]; do
        [[ "$1" == "$name" ]] && echo "$2" && return
        shift
    done
}
case "$1 $2" in
    "repo view") echo Club/skali ;;
    "pr list")
        if compgen -G "$pulls/*.json" > /dev/null; then jq -s . "$pulls"/*.json; else echo '[]'; fi
        ;;
    "pr create")
        git ls-remote --exit-code --heads origin "$(field --head "$@")" > /dev/null || { echo "no branch" >&2; exit 1; }
        ! grep -q '"OPEN"' "$pulls"/*.json 2> /dev/null || { echo "there is one already" >&2; exit 1; }
        number="$(($(ls "$pulls" | wc -l) + 1))"
        jq -n --argjson number "$number" --arg title "$(field --title "$@")" \
            --rawfile body "$(field --body-file "$@")" \
            '{number: $number, state: "OPEN", title: $title, body: $body,
              url: "https://github.com/Club/skali/pull/\($number)"}' > "$pulls/$number.json"
        jq -r .url "$pulls/$number.json"
        ;;
    "api -X")
        number="${4##*/}" title="" body=""
        for argument in "$@"; do
            case "$argument" in
                title=*) title="${argument#title=}" ;;
                body=@*) body="${argument#body=@}" ;;
            esac
        done
        jq --arg title "$title" --rawfile body "$body" '.title = $title | .body = $body' "$pulls/$number.json" \
            > "$pulls/new" && mv "$pulls/new" "$pulls/$number.json"
        ;;
    "release download") cp "$releases/$3/images.yaml" "$(field --dir "$@")/" ;;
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
        sum="$(sha256sum <<< "$2" | cut -d ' ' -f 1)"
        echo "$sum ${2##*:}" >> "$STATE/digests"
        echo "${2##*:}: digest: sha256:$sum size: 1"
        ;;
    pull)
        if [[ -e "$STATE/private" && ! -e "${DOCKER_CONFIG:?}/config.json" ]]; then
            echo "Error response from daemon: unauthorized" >&2
            exit 1
        fi
        ;;
    run)
        [[ "${*: -1}" != migrate || ! -e "$STATE/fail-migrate" ]] || exit 1
        if [[ "${*: -2}" == "describe --json" ]]; then
            image="${*: -3:1}"
            version="$(sed -n "s/^${image##*:} //p" "$STATE/digests" | tail -n 1)"
            cat "$STATE/migrations-$version" 2> /dev/null ||
                echo '{"migrations":[{"version":1,"description":"accounts","checksum":"aaa"}],"modules":[]}'
        fi
        ;;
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
    rm -rf "$source_repo/.git" "$source_repo/backend" "$source_repo/deploy" "$origin" "$state" "$runner"
    mkdir -p "$state" "$source_repo/deploy/production"
    echo "# production's other values" > "$source_repo/deploy/production/values.yaml"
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

# The version pull request
branch=release/production
version_file=deploy/production/version.yaml

# pull <number> <jq filter>: of a pull request
pull() { jq -r "$2" "$state/pulls/$1.json"; }
pull_count() { ls "$state/pulls" 2> /dev/null | wc -l; }
on_branch() { git -C "$origin" show "$branch:$version_file"; }

# merge_version: merges the version pull request, as a squash
merge_version() {
    local open
    open="$(grep -l '"OPEN"' "$state/pulls"/*.json)" || return 1
    git -C "$source_repo" fetch -q "$origin" "$branch" || return 1
    git -C "$source_repo" checkout -q FETCH_HEAD -- "$version_file" || return 1
    git -C "$source_repo" commit -qm "$(jq -r .title "$open") (#1)"
    to_main
    git -C "$source_repo" rev-parse HEAD >> "$state/passed"
    jq '.state = "MERGED"' "$open" > "$open.new" && mv "$open.new" "$open"
}

no_version_branch() { ! git -C "$origin" rev-parse --verify --quiet "refs/heads/$branch" > /dev/null; }

opens_no_pull_request() {
    fresh
    release || return 1
    merge "fix: a fault"
    release || return 1
    [[ "$(published)" == "v0.1.0 v0.1.1" && "$(pull_count)" == 0 ]] && no_version_branch &&
        ! grep -q '^gh pr ' "$state/calls" || { pull_count; cat "$state/calls"; return 1; }
}
check "just release ends after the release: it opens no pull request and pushes no version branch" opens_no_pull_request

# `just deploy <version>`, run by a person in a clone of their own
person="$tmp/person"

# deploy [<version> [flags]]
deploy() {
    rm -rf "$person"
    git clone -q "$origin" "$person" || return 1
    env -u GH_TOKEN -u GITHUB_REPOSITORY STATE="$state" PATH="$tmp/bin:$PATH" \
        just --justfile "$person/justfile" --working-directory "$person" deploy "$@"
}

# released_and_merged <version>: releases, and a person moves production to it
released_and_merged() {
    release && deploy "$1" && merge_version
}

# Two releases, both merged: production runs v0.1.1
two_releases() {
    fresh
    released_and_merged v0.1.0 || return 1
    merge "fix: a fault"
    released_and_merged v0.1.1
}

opens_the_first_one() {
    fresh
    release && deploy v0.1.0 || return 1
    [[ "$(pull_count)" == 1 && "$(pull 1 .title)" == "chore(release): production to v0.1.0" ]] ||
        { cat "$state/calls"; return 1; }
    [[ "$(git -C "$origin" rev-parse "$branch^")" == "$(git -C "$origin" rev-parse main)" &&
        "$(git -C "$origin" diff --name-only main "$branch")" == "$version_file" ]] ||
        { git -C "$origin" diff --stat main "$branch"; return 1; }
    on_branch | grep -qx 'release: v0.1.0' &&
        [[ "$(on_branch | sed -n '/^images:/,$p')" == "$(cat "$state/releases/v0.1.0/images.yaml")" ]] ||
        { on_branch; return 1; }
    pull 1 .body | grep -qi 'first version' && ! pull 1 .body | grep -qi migration || { pull 1 .body; return 1; }
}
check "just deploy opens the first version pull request, which changes only the version file" opens_the_first_one

warns_of_migrations() {
    fresh
    released_and_merged v0.1.0 || return 1
    merge "feat: scores"
    cat > "$state/migrations-v0.2.0" << 'JSON'
{"migrations":[{"version":1,"description":"accounts","checksum":"aaa"}],
 "modules":[{"id":"calendar","migrations":[{"version":2,"description":"add scores","checksum":"bbb"}]}]}
JSON
    release && deploy v0.2.0 || return 1
    local body
    body="$(pull 2 .body)"
    [[ "$(head -n 1 <<< "$body")" == *"Warning"*"migration"* && "$body" == *"calendar: migration 2, add scores"* &&
        "$body" != *"skali: migration 1"* ]] || { echo "$body"; return 1; }
}
check "a migration between the two versions is warned about at the top, and named" warns_of_migrations

no_release_for_the_merge() {
    fresh
    released_and_merged v0.1.0 || return 1
    : > "$state/calls"
    release || return 1
    [[ -z "$(steps)" && "$(released_tags)" == v0.1.0 && "$(pull_count)" == 1 ]] ||
        { echo "steps: $(steps); tags: $(released_tags); pulls: $(pull_count)"; return 1; }
}
check "merging the version pull request gives no release" no_release_for_the_merge

goes_back() {
    two_releases || return 1
    deploy v0.1.0 || return 1
    [[ "$(pull_count)" == 3 && "$(pull 3 .title)" == "chore(release): production to v0.1.0" ]] ||
        { pull_count; cat "$state/calls"; return 1; }
    [[ "$(git -C "$origin" rev-parse "$branch^")" == "$(git -C "$origin" rev-parse main)" &&
        "$(git -C "$origin" diff --name-only main "$branch")" == "$version_file" ]] ||
        { git -C "$origin" diff --stat main "$branch"; return 1; }
    on_branch | grep -qx 'release: v0.1.0' || { on_branch; return 1; }
}
check "just deploy opens the version pull request for an older release without a migration between" goes_back

digests_of_the_release() {
    [[ "$(on_branch | sed -n '/^images:/,$p')" == "$(cat "$state/releases/v0.1.0/images.yaml")" ]] ||
        { on_branch; return 1; }
}
check "the digests are those of the file attached to the release" digests_of_the_release

updates_the_open_one() {
    two_releases || return 1
    merge "fix: another fault"
    release && deploy v0.1.2 || return 1
    deploy v0.1.0 || return 1
    [[ "$(pull_count)" == 3 && "$(pull 3 .title)" == *v0.1.0 && "$(pull 3 .state)" == OPEN ]] &&
        on_branch | grep -qx 'release: v0.1.0' || { pull_count; pull 3 .title; on_branch; return 1; }
}
check "just deploy updates the open version pull request" updates_the_open_one

# the branch and the pull requests are as `before` found them
before() { git -C "$origin" for-each-ref refs/heads; cat "$state"/pulls/*.json; }

says_nothing_about_replacing() {
    two_releases && deploy v0.1.0 || return 1
    local body
    body="$(pull 3 .body)"
    [[ "$body" != *replace* && "$body" != *"Merge it before"* && "$body" == *"Merging this is what deploys v0.1.0"* ]] ||
        { echo "$body"; return 1; }
}
check "the pull request's text does not say that a release replaces it" says_nothing_about_replacing

# refused <version> <text...>: `just deploy` fails, says it all and opens nothing
refused() {
    local version="$1" was text
    shift
    was="$(before)"
    ! deploy "$version" > "$tmp/run" 2>&1 || { echo "succeeded"; cat "$tmp/run"; return 1; }
    for text in "$@"; do
        grep -qF -- "$text" "$tmp/run" || { echo "not said: $text"; cat "$tmp/run"; return 1; }
    done
    [[ "$(before)" == "$was" ]] || { echo "something was changed"; return 1; }
}

says_what_disappears() {
    two_releases && deploy v0.1.0 || return 1
    local body
    body="$(pull 3 .body)"
    [[ "$body" == *"goes back"* && "$body" == *disappear*"- fix: a fault"* && "$body" != *"the start"* &&
        "$body" != *"production to"* ]] || { echo "$body"; return 1; }
}
check "for an older version the pull request says that it goes back, and what disappears" says_what_disappears

goes_forward() {
    fresh
    released_and_merged v0.1.0 || return 1
    merge "fix: skipped"
    release || return 1
    merge "feat: newest"
    release || return 1
    deploy v0.1.1 || return 1
    local body
    body="$(pull 2 .body)"
    [[ "$(pull 2 .title)" == *v0.1.1 && "$body" == *"since v0.1.0"*"- fix: skipped"* && "$body" != *"feat: newest"* &&
        "$body" != *"goes back"* ]] || { echo "$body"; return 1; }
}
check "for a newer version it lists the changes up to that version" goes_forward

# production runs v0.2.0, which added a migration that v0.1.0 lacks
needs_a_restore() {
    fresh
    released_and_merged v0.1.0 || return 1
    merge "feat: scores"
    cat > "$state/migrations-v0.2.0" << 'JSON'
{"migrations":[{"version":1,"description":"accounts","checksum":"aaa"}],
 "modules":[{"id":"calendar","migrations":[{"version":2,"description":"add scores","checksum":"bbb"}]}]}
JSON
    released_and_merged v0.2.0 || return 1
    refused v0.1.0 "calendar: migration 2, add scores" "restore" || return 1
    ! grep -q 'skali: migration 1' "$tmp/run" || { cat "$tmp/run"; return 1; }
}
check "with a migration between, just deploy does not go back: it names it and says that a restore is needed" needs_a_restore

unknown_version() {
    two_releases || return 1
    refused v9.9.9 "there is no release v9.9.9" "v0.1.1 v0.1.0"
}
check "an unknown version is refused, and the latest ones are listed" unknown_version

runs_already() {
    two_releases || return 1
    refused v0.1.1 "production already runs v0.1.1"
}
check "the version that production already runs is refused" runs_already

own_login() {
    two_releases || return 1
    : > "$state/calls"
    deploy v0.1.0 || return 1
    ! grep -q '^docker login' "$state/calls" || { cat "$state/calls"; return 1; }
    [[ "$(git -C "$origin" log -1 --format='%an %cn' "$branch")" == "Ann Ann" ]] ||
        { git -C "$origin" log -1 --format='%an %cn' "$branch"; return 1; }
}
check "just deploy works as the one who runs it, without a token or a login of its own" own_login

# A repo on Gitea: the releases and their tags are on GitHub, the version pull
# request is on Gitea
cat > "$tmp/bin/gt" << 'STUB'
#!/usr/bin/env bash
echo "gt $*" >> "$STATE/calls"
pull="$STATE/gitea-pull.json"
case "$2 $3" in
    "repos/club/skali/pulls?"*) if [[ -e "$pull" ]]; then jq -s '[.]' "$pull"; else echo '[[]]'; fi ;;
    "-X POST") jq '. + {number: 7, state: "open", merged: false, html_url: "http://gitea.example/club/skali/pulls/7",
        head: {label: .head, sha: "0"}}' > "$pull" && cat "$pull" ;;
    "-X PATCH")
        [[ "$4" == repos/club/skali/pulls/7 ]] || exit 1
        jq -s '.[0] + {title: .[1].title, body: .[1].body}' "$pull" - > "$pull.new" && mv "$pull.new" "$pull" && cat "$pull"
        ;;
    *) exit 1 ;;
esac
STUB
chmod +x "$tmp/bin/gt"

# deploy_on_gitea <version>: from a clone whose remote has no tags
deploy_on_gitea() {
    rm -rf "$person"
    git clone -q --no-tags "$tmp/club/skali.git" "$person" || return 1
    echo '{"service": "gitea", "releases": "https://github.com/Club/skali"}' > "$person/.skali.json"
    env -u GH_TOKEN -u GITHUB_REPOSITORY STATE="$state" PATH="$tmp/bin:$PATH" GIT_CONFIG_COUNT=1 \
        GIT_CONFIG_KEY_0="url.$origin.insteadOf" GIT_CONFIG_VALUE_0=https://github.com/Club/skali.git \
        just --justfile "$person/justfile" --working-directory "$person" deploy "$@"
}

deploys_on_gitea() {
    two_releases || return 1
    local gitea="$tmp/club/skali.git" title
    rm -rf "$gitea" && mkdir -p "$tmp/club"
    git clone -q --bare --single-branch --branch main --no-tags "$origin" "$gitea"
    merge "fix: another fault"
    release || return 1
    git -C "$gitea" fetch -q --no-tags "$origin" main:main
    was="$(before)"
    : > "$state/calls"
    deploy_on_gitea v0.1.2 > "$tmp/run" 2>&1 || { cat "$tmp/run"; return 1; }
    [[ "$(git -C "$gitea" show "$branch:$version_file" | sed -n 's/^release: //p')" == v0.1.2 && "$(before)" == "$was" ]] ||
        { echo "not on Gitea, or GitHub was changed"; return 1; }
    jq -e '.title == "chore(release): production to v0.1.2" and .base == "main"
        and (.body | contains("then publishing `main` on GitHub"))' "$state/gitea-pull.json" > /dev/null ||
        { cat "$state/gitea-pull.json"; return 1; }
    grep -q 'pulls/7' "$tmp/run" && grep -q "publish main there after the merge" "$tmp/run" || { cat "$tmp/run"; return 1; }
    ! grep -qE '^gh (pr|api)' "$state/calls" || { cat "$state/calls"; return 1; }
    # again, and for another version
    deploy_on_gitea v0.1.2 2>&1 | grep -q 'already moves production to v0.1.2' || return 1
    deploy_on_gitea v0.1.0 > "$tmp/run" 2>&1 || { cat "$tmp/run"; return 1; }
    title="$(jq -r .title "$state/gitea-pull.json")"
    [[ "$title" == *v0.1.0 && "$(grep -c '^gt api -X POST' "$state/calls")" == 1 ]] || { echo "$title"; return 1; }
}
check "on Gitea just deploy reads GitHub's releases, and opens and updates the pull request in Gitea" deploys_on_gitea

leaves_the_open_one() {
    fresh
    release && deploy v0.1.0 || return 1
    local was
    was="$(git -C "$origin" rev-parse "$branch"; cat "$state"/pulls/*.json)"
    merge "fix: a fault"
    release || return 1
    [[ "$(git -C "$origin" rev-parse "$branch"; cat "$state"/pulls/*.json)" == "$was" ]] ||
        { echo "something was changed"; return 1; }
}
check "just release leaves a person's open version pull request as it is" leaves_the_open_one

# `just deploy` without a version

# shows <line...>: `just deploy` says each of those lines, and changes nothing:
# no branch, no pull request, and nothing in the person's checkout
shows() {
    local was line
    was="$(git -C "$origin" for-each-ref; cat "$state"/pulls/*.json 2> /dev/null)"
    : > "$state/calls"
    deploy > "$tmp/shown" 2>&1 || { cat "$tmp/shown"; return 1; }
    for line in "$@"; do
        grep -qxF -- "$line" "$tmp/shown" || { echo "not said: $line"; cat "$tmp/shown"; return 1; }
    done
    [[ "$(git -C "$origin" for-each-ref; cat "$state"/pulls/*.json 2> /dev/null)" == "$was" &&
        -z "$(git -C "$person" status --porcelain)" &&
        "$(git -C "$person" rev-parse HEAD)" == "$(git -C "$origin" rev-parse main)" ]] ||
        { echo "something was changed"; return 1; }
    ! grep -qE '^gh (pr|api|release (create|upload|edit))' "$state/calls" || { cat "$state/calls"; return 1; }
}

values=deploy/production/values.yaml

shows_how_far_behind() {
    fresh
    merge "feat: production" "$values"
    released_and_merged v0.1.0 || return 1
    merge "fix: a fault"
    release || return 1
    merge "fix: another fault"
    release || return 1
    shows "production runs v0.1.0" "latest release: v0.1.2" "releases between them: 2, the latest included" \
        "database migrations: none" "to deploy the latest: just deploy v0.1.2"
}
check "just deploy shows what production runs, how far behind it is and the command, and changes nothing" \
    shows_how_far_behind

shows_migrations() {
    fresh
    released_and_merged v0.1.0 || return 1
    merge "feat: scores"
    cat > "$state/migrations-v0.2.0" << 'JSON'
{"migrations":[{"version":1,"description":"accounts","checksum":"aaa"}],
 "modules":[{"id":"calendar","migrations":[{"version":2,"description":"add scores","checksum":"bbb"}]}]}
JSON
    release || return 1
    shows "releases between them: 1, the latest included" \
        "database migrations: yes, and going back past them means restoring the database" \
        "- calendar: migration 2, add scores" "to deploy the latest: just deploy v0.2.0"
}
check "just deploy says which database migrations the releases bring" shows_migrations

shows_that_there_is_nothing_newer() {
    two_releases || return 1
    shows "production runs v0.1.1" "latest release: v0.1.1" "there is nothing newer to deploy" || return 1
    ! grep -q 'just deploy' "$tmp/shown" || { cat "$tmp/shown"; return 1; }
}
check "just deploy says that there is nothing newer when production runs the latest release" \
    shows_that_there_is_nothing_newer

# a remote as it was before production had its values file
fresh_without_values() {
    fresh
    git -C "$source_repo" rm -q "$values"
    git -C "$source_repo" commit -qm "feat: before production"
    to_main
    git -C "$source_repo" rev-parse HEAD > "$state/passed"
}

# the first releases are from before production's values file
shows_the_first_version() {
    fresh_without_values
    release || return 1
    merge "feat: production" "$values"
    release || return 1
    merge "fix: a fault"
    release || return 1
    shows "production has no version yet" "latest release: v0.2.1" \
        "releases production can run: 2" \
        "without $values, so production cannot run them: v0.1.0" \
        "database migrations: no version to compare with" "to deploy the latest: just deploy v0.2.1"
}
check "just deploy without a version in production counts only releases with a values file, and names the others" \
    shows_the_first_version

shows_that_there_is_no_release() {
    fresh
    shows "production has no version yet" "there are no releases yet" || return 1
    ! grep -q 'just deploy v' "$tmp/shown" || { cat "$tmp/shown"; return 1; }
}
check "just deploy says when there is no release yet" shows_that_there_is_no_release

refuses_a_release_without_values() {
    fresh_without_values
    release || return 1
    merge "feat: production" "$values"
    release || return 1
    merge "fix: a fault"
    release || return 1
    refused v0.1.0 "v0.1.0 lacks $values" "The oldest release that can be deployed is v0.2.0."
}
check "just deploy refuses a release without a values file, names the oldest that can, and changes nothing" \
    refuses_a_release_without_values

refuses_without_one_to_name() {
    fresh_without_values
    release || return 1
    refused v0.1.0 "v0.1.0 lacks $values" || return 1
    ! grep -q 'oldest release' "$tmp/run" || { cat "$tmp/run"; return 1; }
}
check "just deploy names no other release when none has a values file" refuses_without_one_to_name

# `--database` and `--without-backups`: the switch to a restored database
# (ADR 0035).

# the cluster: the rehearsal has the database database-restored, whose applied
# migrations are in $STATE/applied
cat > "$tmp/bin/k3d" << 'STUB'
#!/usr/bin/env bash
echo '[{"name":"skali","serversRunning":1}]'
STUB
cat > "$tmp/bin/kubectl" << 'STUB'
#!/usr/bin/env bash
echo "kubectl $*" >> "$STATE/calls"
case "$*" in
    *"get namespace "*) echo namespace/skali-demo-production ;;
    *"get cluster.postgresql.cnpg.io database-restored "*) echo database-restored-1 ;;
    *"get cluster.postgresql.cnpg.io "*) ;;
    *" exec database-restored-1 "*)
        cat "$STATE/applied" 2> /dev/null || printf 'skali\t1\taaa\taccounts\n'
        ;;
    *) exit 1 ;;
esac
STUB
chmod +x "$tmp/bin/k3d" "$tmp/bin/kubectl"

# switch <args...>: `just deploy` with more than a version, what it says in $tmp/run
switch() {
    XDG_DATA_HOME="$tmp/data" deploy "$@" > "$tmp/run" 2>&1
}

# with_chart <what>: the next merge is a release whose chart has backups, or
# also the database's name
with_chart() {
    mkdir -p "$source_repo/deploy/chart/templates"
    echo 'kind: ObjectStore' > "$source_repo/deploy/chart/templates/backup.yaml"
    if [[ "$1" == name ]]; then
        echo '{"properties":{"database":{"properties":{"name":{}}}}}'
    else
        echo '{"properties":{"database":{"properties":{}}}}'
    fi > "$source_repo/deploy/chart/values.schema.json"
    git -C "$source_repo" add -A
    git -C "$source_repo" commit -qm "feat: $1 in the chart"
    to_main
    git -C "$source_repo" rev-parse HEAD >> "$state/passed"
}

# production runs v0.1.0, whose chart knows the database's name
runs_with_names() {
    fresh
    with_chart name
    released_and_merged v0.1.0
}

# said <text...>
says_all() {
    local text
    for text in "$@"; do
        grep -qF -- "$text" "$tmp/run" || { echo "not said: $text"; cat "$tmp/run"; return 1; }
    done
}

# switch_refused <text> <args...>: fails, says so, and opens or changes nothing
switch_refused() {
    local text="$1" was
    shift
    was="$(before)"
    ! switch "$@" || { echo "succeeded"; cat "$tmp/run"; return 1; }
    says_all "$text" && [[ "$(before)" == "$was" ]] || { echo "or something was changed"; return 1; }
}

sets_both() {
    runs_with_names || return 1
    switch v0.1.0 --database database-restored || { cat "$tmp/run"; return 1; }
    [[ "$(on_branch | grep -E '^(release|database):')" == $'release: v0.1.0\ndatabase: database-restored' ]] ||
        { on_branch; return 1; }
    [[ "$(pull 2 .title)" == *v0.1.0*database-restored && "$(pull 2 .body)" == *database-restored*"db-remove demo-production database"* ]] ||
        { pull 2 .title; pull 2 .body; return 1; }
}
check "just deploy --database sets the version and the database, also for the version production runs" sets_both

keeps_the_name() {
    merge_version || return 1
    merge "fix: a fault"
    release || return 1
    switch v0.1.1 || { cat "$tmp/run"; return 1; }
    on_branch | grep -qx 'database: database-restored' || { on_branch; return 1; }
    merge_version || return 1
    switch_refused "production already runs v0.1.1" v0.1.1 --database database-restored
}
check "later version pull requests keep the database's name" keeps_the_name

refuses_a_chart_without_the_value() {
    fresh
    with_chart backups
    released_and_merged v0.1.0 || return 1
    with_chart name
    release || return 1
    merge "fix: a fault"
    release || return 1
    switch_refused "the oldest release that can is v0.2.0" v0.1.0 --database database-restored
}
check "just deploy refuses a release whose chart does not know the database's name, and names the oldest that does" \
    refuses_a_chart_without_the_value

# v0.2.0 added a migration that v0.1.0 lacks; production runs v0.2.0
back_past_a_migration() {
    runs_with_names || return 1
    merge "feat: scores"
    cat > "$state/migrations-v0.2.0" << 'JSON'
{"migrations":[{"version":1,"description":"accounts","checksum":"aaa"}],
 "modules":[{"id":"calendar","migrations":[{"version":2,"description":"add scores","checksum":"bbb"}]}]}
JSON
    cat > "$state/migrations-v0.1.0" << 'JSON'
{"migrations":[{"version":1,"description":"accounts","checksum":"aaa"}],
 "modules":[{"id":"calendar","migrations":[]}]}
JSON
    released_and_merged v0.2.0
}
goes_back_with_a_restore() {
    back_past_a_migration || return 1
    switch_refused "just db-restore demo-production" v0.1.0 || return 1
    printf 'skali\t1\taaa\taccounts\ncalendar\t2\tbbb\tadd scores\n' > "$state/applied"
    switch_refused "calendar: migration 2, add scores" v0.1.0 --database database-restored || return 1
    switch_refused "there is no database database-other" v0.1.0 --database database-other || return 1
    rm "$state/applied"
    switch v0.1.0 --database database-restored || { cat "$tmp/run"; return 1; }
    [[ "$(on_branch | grep -E '^(release|database):')" == $'release: v0.1.0\ndatabase: database-restored' &&
        "$(pull 3 .body)" == *"goes back"* ]] || { on_branch; pull 3 .body; return 1; }
}
check "just deploy goes back past a migration with a restored database that fits, and else says why not" \
    goes_back_with_a_restore

names_the_set_deployment() {
    back_past_a_migration || return 1
    SKALI_PRODUCTION_DEPLOYMENT=e2e-101 switch_refused "just db-restore e2e-101" v0.1.0
}
check "just deploy acts on the deployment that SKALI_PRODUCTION_DEPLOYMENT names" names_the_set_deployment

refuses_a_release_without_backups() {
    fresh
    released_and_merged v0.1.0 || return 1
    with_chart name
    released_and_merged v0.2.0 || return 1
    switch_refused "--without-backups" v0.1.0 || return 1
    switch v0.1.0 --without-backups || { cat "$tmp/run"; return 1; }
    on_branch | grep -qx 'release: v0.1.0' || { on_branch; return 1; }
}
check "just deploy refuses a release from before backups unless --without-backups confirms it" \
    refuses_a_release_without_backups

if ((failed)); then
    echo "$failed selftest check(s) failed."
    exit 1
fi
