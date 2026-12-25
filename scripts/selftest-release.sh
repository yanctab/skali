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

if ((failed)); then
    echo "$failed selftest check(s) failed."
    exit 1
fi
