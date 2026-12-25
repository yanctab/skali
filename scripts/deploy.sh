#!/usr/bin/env bash
# Opens the version pull request for any release, older or newer, or updates the
# open one (ADR 0027); merging it is what deploys. Run by a person, with their
# own gh login and their own right to push.
#
#   deploy.sh <version>    for example v0.3.0
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/version-lib.sh"

# older_text <release> <production>: the text for going back
older_text() {
    echo "**This goes back**, from $2, which production runs now, to $1."
    echo
    echo "These changes disappear:"
    echo
    changes "$1" "$2" || return 1
    echo
    echo "**Merging this is what deploys $1.**"
}

deploy() (
    version="$1"
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] || die "only skali itself has releases; a variant repo has none yet"
    require git gh jq
    origin="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    GITHUB_REPOSITORY="$(gh repo view "$origin" --json nameWithOwner --jq .nameWithOwner)" ||
        die "GitHub could not be asked about $origin; are you logged in ('gh auth login')?"
    git -C "$REPO_DIR" fetch --quiet --tags origin main

    all="$(releases)" || exit 1
    if ! grep -qxF -- "$version" <<< "$all"; then
        [[ -n "$all" ]] || die "there is no release $version: there are no releases yet"
        die "there is no release $version. The latest: $(tail -n 5 <<< "$all" | sort -rV | paste -sd ' ')"
    fi
    production="$(production_release)"
    [[ "$version" != "$production" ]] || die "production already runs $version"

    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    write_version_file "$version" "$work"
    [[ -z "$production" ]] || require docker
    if [[ -n "$production" ]] && is_newer "$production" "$version"; then
        compare_migrations "$work" || exit 1
        lost="$(migrations_beyond "$work/new-migrations" "$work/old-migrations")"
        [[ -z "$lost" ]] || die "going back to $version takes a restore of the database, so no pull request was opened.
skali refuses a database with migrations it does not know (ADR 0027), and these lie between
$version and $production, which production runs now:
$lost
Restoring comes with https://github.com/$GITHUB_REPOSITORY/issues/541."
        older_text "$version" "$production" > "$work/text.md" || die "the text could not be written"
    else
        version_text "$version" "$production" "$work" > "$work/text.md" || die "the text could not be written"
    fi
    # release.sh looks for this sentence, and leaves the choice until then
    {
        echo
        echo "Chosen by hand with \`just deploy $version\`. $(replaced_after "$(tail -n 1 <<< "$all")")."
        echo "Merge it before that."
    } >> "$work/text.md"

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
