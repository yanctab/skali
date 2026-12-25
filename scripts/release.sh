#!/usr/bin/env bash
# skali's releases (ADR 0027): the demo's two images in GHCR and a GitHub
# Release with its tag.
#
#   release.sh decide <commit> [<last release tag>]
#                  print the number the commit would be released as, or nothing
#                  when what runs has not changed since the last release
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# The paths, one a line, that hold only documentation or tests. Every other path
# counts as something that runs.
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

case "${1:-}" in
    decide) decide "$2" "${3:-}" ;;
    *) die "usage: release.sh decide <commit> [<last release tag>]" ;;
esac
