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
cp "$skali/scripts/"{lib,release,deploy,version-lib}.sh "$source_repo/scripts/"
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
        [[ ! -e "$STATE/fail-pr" ]] || { echo "GitHub Actions is not permitted to create pull requests" >&2; exit 1; }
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

opens_the_first_one() {
    fresh
    release || return 1
    [[ "$(pull_count)" == 1 && "$(pull 1 .title)" == "chore(release): production to v0.1.0" ]] ||
        { cat "$state/calls"; return 1; }
    [[ "$(git -C "$origin" rev-parse "$branch^")" == "$(git -C "$origin" rev-parse main)" &&
        "$(git -C "$origin" diff --name-only main "$branch")" == "$version_file" ]] ||
        { git -C "$origin" diff --stat main "$branch"; return 1; }
    on_branch | grep -qx 'release: v0.1.0' &&
        [[ "$(on_branch | sed -n '/^images:/,$p')" == "$(cat "$state/releases/v0.1.0/images.yaml")" ]] ||
        { on_branch; return 1; }
    pull 1 .body | grep -qi 'first version' && ! pull 1 .body | grep -qi migration || { pull 1 .body; return 1; }
    [[ "$(grep -n -m 1 '^gh pr create' "$state/calls" | cut -d : -f 1)" -gt \
        "$(grep -n -m 1 '^gh release edit' "$state/calls" | cut -d : -f 1)" ]] || { echo "before the release"; return 1; }
}
check "just release opens the version pull request, which changes only the version file" opens_the_first_one

one_for_the_newest() {
    merge "fix: a fault"
    release || return 1
    [[ "$(pull_count)" == 1 && "$(pull 1 .title)" == "chore(release): production to v0.1.1" ]] &&
        on_branch | grep -qx 'release: v0.1.1' && pull 1 .body | grep -qi 'first version' ||
        { pull_count; pull 1 .title; on_branch; return 1; }
}
check "there is only one version pull request, for the newest release" one_for_the_newest

lists_all_since_production() {
    fresh
    release && merge_version || return 1
    merge "fix: skipped"
    release || return 1
    merge "feat: newest"
    release || return 1
    local body
    body="$(pull 2 .body)"
    [[ "$(pull_count)" == 2 && "$body" == *"since v0.1.0"* && "$body" == *"fix: skipped"* &&
        "$body" == *"feat: newest"* && "$body" != *"the start"* && "$body" != *"production to"* &&
        "$body" != *[Mm]igration* ]] || { echo "$body"; return 1; }
}
check "it lists the changes since the version production runs, also of skipped versions" lists_all_since_production

warns_of_migrations() {
    fresh
    release && merge_version || return 1
    merge "feat: scores"
    cat > "$state/migrations-v0.2.0" << 'JSON'
{"migrations":[{"version":1,"description":"accounts","checksum":"aaa"}],
 "modules":[{"id":"calendar","migrations":[{"version":2,"description":"add scores","checksum":"bbb"}]}]}
JSON
    release || return 1
    local body
    body="$(pull 2 .body)"
    [[ "$(head -n 1 <<< "$body")" == *"Warning"*"migration"* && "$body" == *"calendar: migration 2, add scores"* &&
        "$body" != *"skali: migration 1"* ]] || { echo "$body"; return 1; }
}
check "a migration between the two versions is warned about at the top, and named" warns_of_migrations

never_back() {
    fresh
    release || return 1
    merge "fix: a fault"
    release || return 1
    local tip
    tip="$(git -C "$origin" rev-parse "$branch")"
    # an older run that sees only the older release
    touch "$state/releases/v0.1.1/draft"
    git -C "$origin" tag -d v0.1.1 > /dev/null
    git -C "$origin" update-ref refs/heads/main "$(git -C "$origin" rev-parse v0.1.0)"
    release || return 1
    [[ "$(pull 1 .title)" == *v0.1.1 && "$(git -C "$origin" rev-parse "$branch")" == "$tip" ]] ||
        { pull 1 .title; on_branch; return 1; }
}
check "an older run does not move the pull request back" never_back

leaves_a_rollback() {
    fresh
    release && merge_version || return 1
    merge "fix: a fault"
    release && merge_version || return 1
    # production goes back to the first release, by a pull request of a person
    git -C "$source_repo" checkout -q HEAD~2 -- "$version_file"
    git -C "$source_repo" commit -qm "chore(release): back to v0.1.0"
    to_main
    git -C "$source_repo" rev-parse HEAD >> "$state/passed"
    release || return 1
    [[ "$(pull_count)" == 2 ]] || { echo "opened again"; return 1; }
}
check "a version that was merged is not proposed again" leaves_a_rollback

no_release_for_the_merge() {
    fresh
    release && merge_version || return 1
    : > "$state/calls"
    release || return 1
    [[ -z "$(steps)" && "$(released_tags)" == v0.1.0 && "$(pull_count)" == 1 ]] ||
        { echo "steps: $(steps); tags: $(released_tags); pulls: $(pull_count)"; return 1; }
}
check "merging the version pull request gives no release and no new pull request" no_release_for_the_merge

opens_only_the_missing_one() {
    fresh
    touch "$state/fail-pr"
    ! release > "$tmp/run" 2>&1 || { echo "succeeded"; return 1; }
    grep -q 'create pull requests' "$tmp/run" && [[ "$(published)" == v0.1.0 ]] || { cat "$tmp/run"; return 1; }
    rm "$state/fail-pr"
    : > "$state/calls"
    release || return 1
    [[ -z "$(steps)" && "$(pull_count)" == 1 ]] || { echo "steps: $(steps); pulls: $(pull_count)"; return 1; }
}
check "running a stopped run again opens the pull request if only that was missing" opens_only_the_missing_one

# `just deploy <version>`, run by a person in a clone of their own
person="$tmp/person"

# deploy <version>
deploy() {
    rm -rf "$person"
    git clone -q "$origin" "$person" || return 1
    env -u GH_TOKEN -u GITHUB_REPOSITORY STATE="$state" PATH="$tmp/bin:$PATH" \
        just --justfile "$person/justfile" --working-directory "$person" deploy "$1"
}

# Two releases, both merged: production runs v0.1.1
two_releases() {
    fresh
    release && merge_version || return 1
    merge "fix: a fault"
    release && merge_version
}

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
    release || return 1
    deploy v0.1.0 || return 1
    [[ "$(pull_count)" == 3 && "$(pull 3 .title)" == *v0.1.0 && "$(pull 3 .state)" == OPEN ]] &&
        on_branch | grep -qx 'release: v0.1.0' || { pull_count; pull 3 .title; on_branch; return 1; }
}
check "just deploy updates the open version pull request" updates_the_open_one

# the branch and the pull requests are as `before` found them
before() { git -C "$origin" for-each-ref refs/heads; cat "$state"/pulls/*.json; }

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
    release && merge_version || return 1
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
    release && merge_version || return 1
    merge "feat: scores"
    cat > "$state/migrations-v0.2.0" << 'JSON'
{"migrations":[{"version":1,"description":"accounts","checksum":"aaa"}],
 "modules":[{"id":"calendar","migrations":[{"version":2,"description":"add scores","checksum":"bbb"}]}]}
JSON
    release && merge_version || return 1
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

# production runs v0.1.0, the newest is v0.1.2, and a person has chosen v0.1.1
chosen_by_hand() {
    fresh
    release && merge_version || return 1
    merge "fix: a fault"
    release || return 1
    merge "fix: another fault"
    release || return 1
    deploy v0.1.1
}
kept_without_a_new_release() {
    chosen_by_hand || return 1
    merge "docs: describe it" README.md
    release || return 1
    [[ "$(pull 2 .title)" == *v0.1.1 ]] && on_branch | grep -qx 'release: v0.1.1' || { pull 2 .title; return 1; }
}
check "the release job leaves a version chosen by hand while there is no new release" kept_without_a_new_release

next_release_updates_it() {
    chosen_by_hand || return 1
    merge "fix: a third fault"
    release || return 1
    [[ "$(pull_count)" == 2 && "$(pull 2 .title)" == *v0.1.3 ]] && on_branch | grep -qx 'release: v0.1.3' ||
        { pull_count; pull 2 .title; return 1; }
}
check "the next release updates the pull request as usual" next_release_updates_it

if ((failed)); then
    echo "$failed selftest check(s) failed."
    exit 1
fi
