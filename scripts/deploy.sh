#!/usr/bin/env bash
# Moves production to a release (ADR 0027). Run by a person, with their own gh
# login and, to open the pull request, their own right to push.
#
#   deploy.sh              shows what production runs and what is newer; changes
#                          nothing
#   deploy.sh <version>    for example v0.3.0: opens the version pull request for
#                          any release, older or newer, or updates the open one;
#                          merging it is what deploys
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/version-lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/gitea-lib.sh"

# older_text <release> <production>: the text for going back
older_text() {
    echo "**This goes back**, from $2, which production runs now, to $1."
    echo
    echo "These changes disappear:"
    echo
    changes "$1" "$2" || return 1
    echo
    deploys_text "$1"
}

# Production's other values, which Argo CD reads from the release's tag
values_file=deploy/production/values.yaml

# Gets what both forms need: the repo on GitHub, its tags and main
ask_github() {
    local origin
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] || die "only skali itself has releases; a variant repo has none yet"
    require git gh jq
    origin="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    if work_is_on_gitea; then
        origin="$(releases_url)" || exit 1
    fi
    GITHUB_REPOSITORY="$(gh repo view "$origin" --json nameWithOwner --jq .nameWithOwner)" ||
        die "GitHub could not be asked about $origin; are you logged in ('gh auth login')?"
    git -C "$REPO_DIR" fetch --quiet --tags origin main
    # CI on GitHub makes the releases, so their tags are only there
    ! work_is_on_gitea || git -C "$REPO_DIR" fetch --quiet "$origin" 'refs/tags/v*:refs/tags/v*'
}

# What production runs, what is newer, and the command that moves it there
status() (
    ask_github
    all="$(releases)" || exit 1
    production="$(production_release)"
    if [[ -n "$production" ]]; then
        echo "production runs $production"
    else
        echo "production has no version yet"
    fi
    if [[ -z "$all" ]]; then
        echo "there are no releases yet"
        return 0
    fi
    latest="$(tail -n 1 <<< "$all")"
    echo "latest release: $latest"

    if [[ -z "$production" ]]; then
        # a release from before the values file cannot be run
        without=()
        for release in $all; do
            git -C "$REPO_DIR" cat-file -e "$release:$values_file" 2> /dev/null || without+=("$release")
        done
        echo "releases production can run: $(($(wc -l <<< "$all") - ${#without[@]}))"
        ((${#without[@]} == 0)) ||
            echo "without $values_file, so production cannot run them: ${without[*]}"
        echo "database migrations: no version to compare with"
    else
        between=0
        for release in $all; do
            ! is_newer "$release" "$production" || between=$((between + 1))
        done
        if ((between == 0)); then
            echo "there is nothing newer to deploy"
            return 0
        fi
        echo "releases between them: $between, the latest included"
        require docker
        work="$(mktemp -d)"
        trap 'rm -rf "$work"' EXIT
        write_version_file "$latest" "$work"
        compare_migrations "$work" || exit 1
        added="$(migrations_beyond "$work/old-migrations" "$work/new-migrations")"
        if [[ -z "$added" ]]; then
            echo "database migrations: none"
        else
            echo "database migrations: yes, and going back past them means restoring the database"
            echo "$added"
        fi
    fi
    echo "to deploy the latest: just deploy $latest"
)

deploy() (
    version="$1"
    ask_github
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

    title="$(version_title "$version")"
    pulls="$(version_pulls)" || exit 1
    open="$(open_pull "$pulls")"
    if says "$open" "$title" "$work"; then
        echo "the version pull request already moves production to $version: $(jq -r .url <<< "$open")"
        return 0
    fi
    url="$(propose "$title" "$work" "$open")" || exit 1
    echo "merging the version pull request moves production to $version: $url"
    ! work_is_on_gitea || echo "production follows GitHub: publish main there after the merge, with 'just release' in skali-factory"
)

[[ $# -le 1 ]] || die "usage: deploy.sh [<version>]"
if [[ -n "${1:-}" ]]; then
    deploy "$1"
else
    status
fi
