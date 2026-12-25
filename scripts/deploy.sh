#!/usr/bin/env bash
# Opens the version pull request for any release, older or newer, or updates the
# open one (ADR 0027); merging it is what deploys. Run by a person, with their
# own gh login and their own right to push.
#
#   deploy.sh <version>    for example v0.3.0
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/version-lib.sh"

deploy() (
    version="$1"
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] || die "only skali itself has releases; a variant repo has none yet"
    require git gh jq
    origin="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    GITHUB_REPOSITORY="$(gh repo view "$origin" --json nameWithOwner --jq .nameWithOwner)" ||
        die "GitHub could not be asked about $origin; are you logged in ('gh auth login')?"
    git -C "$REPO_DIR" fetch --quiet --tags origin main

    production="$(production_release)"

    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    write_version_file "$version" "$work"
    version_text "$version" "$production" "$work" > "$work/text.md" || die "the text could not be written"

    title="$(version_title "$version")"
    pulls="$(version_pulls)" || exit 1
    open="$(open_pull "$pulls")"
    if says "$open" "$title" "$work"; then
        echo "the version pull request already moves production to $version: $(jq -r .url <<< "$open")"
        return 0
    fi
    url="$(propose "$title" "$work" "$open" "")" || exit 1
    echo "merging the version pull request moves production to $version: $url"
)

[[ $# == 1 ]] || die "usage: deploy.sh <version>"
deploy "$1"
