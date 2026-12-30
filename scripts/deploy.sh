#!/usr/bin/env bash
# Moves production to a release (ADR 0027). Run by a person, with their own gh
# login and, to open the pull request, their own right to push.
#
#   deploy.sh              shows what production runs and what is newer; changes
#                          nothing
#   deploy.sh <version>    for example v0.3.0: opens the version pull request for
#                          any release, older or newer, or updates the open one;
#                          merging it is what deploys
#   deploy.sh <version> --database <name>
#                          the same, and switches to that database, which `just
#                          db-restore` made; the version may be the one that runs
#   deploy.sh <version> --without-backups
#                          also a release from before backups, which ends them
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

# switch_text <new database> <old database>: the text for a switch
switch_text() {
    echo "**This switches to the database \`$1\`**, restored from backups. What was written to"
    echo "\`$2\` after the restored time is not in it. It is backed up under its own name."
    echo
    echo "\`$2\` is kept until \`just db-remove $SKALI_PRODUCTION_DEPLOYMENT $2\` removes it."
}

# database_fits <database> <version file folder>: the database is in the
# rehearsal, and the version's program knows every migration applied to it
database_fits() {
    local database="$1" work="$2" pod misfits described
    require docker
    in_local_deployment "$SKALI_PRODUCTION_DEPLOYMENT"
    pod="$("${kube[@]}" get cluster.postgresql.cnpg.io "$database" --ignore-not-found \
        -o 'jsonpath={.status.currentPrimary}' --request-timeout=10s)" || die "the local cluster does not answer"
    [[ -n "$pod" ]] || die "there is no database $database in the deployment $SKALI_PRODUCTION_DEPLOYMENT, so no pull request
was opened: 'just db-restore $SKALI_PRODUCTION_DEPLOYMENT' makes one"
    "${kube[@]}" exec "$pod" -c postgres --request-timeout=30s -- \
        psql -d skali -qXtA -F $'\t' -v ON_ERROR_STOP=1 \
        -c "SELECT module, version, checksum, description FROM skali.migration_history ORDER BY module, version" \
        > "$work/applied" || die "the database $database could not be read, so no pull request was opened"
    described="$(describe_of "$(named_program < "$work/version.yaml")")" || exit 1
    listed_migrations <<< "$described" > "$work/known" || die "the migrations could not be read"
    jq -r '"skali", .modules[].id' <<< "$described" > "$work/modules" || die "the migrations could not be read"
    # a module that the program does not have at all is left alone by skali
    awk -F '\t' 'NR == FNR { module[$1] = 1; next } $1 in module' "$work/modules" "$work/applied" > "$work/relevant"
    misfits="$(migrations_beyond "$work/known" "$work/relevant")"
    [[ -z "$misfits" ]] || die "the database $database does not fit this version, so no pull request was opened.
Its applied migrations that the version lacks, or has with another content:
$misfits
Restore to a time before they were applied, or deploy a version that has them."
}

# Production's other values, which Argo CD reads from the release's tag
values_file=deploy/production/values.yaml

# require_values <release> <releases, the oldest first>: a release without that
# file cannot be run
require_values() {
    local release oldest=""
    ! git -C "$REPO_DIR" cat-file -e "$1:$values_file" 2> /dev/null || return 0
    for release in $2; do
        ! git -C "$REPO_DIR" cat-file -e "$release:$values_file" 2> /dev/null || { oldest="$release" && break; }
    done
    die "$1 lacks $values_file, so production cannot run it, and no pull request was opened.${oldest:+
The oldest release that can be deployed is $oldest.}"
}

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
    database="$(production_database)"
    if [[ -n "$production" ]]; then
        echo "production runs $production"
        [[ "$database" == "$default_database" ]] || echo "with the database $database"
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
    version="$1" wanted="$2" without_backups="$3"
    ask_github
    all="$(releases)" || exit 1
    if ! grep -qxF -- "$version" <<< "$all"; then
        [[ -n "$all" ]] || die "there is no release $version: there are no releases yet"
        die "there is no release $version. The latest: $(tail -n 5 <<< "$all" | sort -rV | paste -sd ' ')"
    fi
    production="$(production_release)"
    current="$(production_database)"
    database="${wanted:-$current}"
    switches=""
    [[ "$database" == "$current" ]] || switches=1
    [[ "$version" != "$production" || -n "$switches" ]] ||
        die "production already runs $version${wanted:+ with the database $wanted}"
    require_values "$version" "$all"
    if [[ "$database" != "$default_database" ]] && ! knows_database_name "$version"; then
        oldest=""
        for release in $all; do
            ! knows_database_name "$release" || { oldest="$release" && break; }
        done
        die "the chart of $version does not know the database's name, so it cannot use $database.
${oldest:+the oldest release that can is $oldest}${oldest:-no release can yet}"
    fi
    if [[ -z "$without_backups" && -n "$production" ]] && has_backups "$production" && ! has_backups "$version"; then
        die "$version is from before backups: deploying it would switch them off, so no pull request was
opened. 'just deploy $version --without-backups' does it all the same."
    fi

    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    write_version_file "$version" "$work" "$database"
    [[ -z "$production" ]] || require docker
    [[ -z "$switches" ]] || database_fits "$database" "$work"
    if [[ "$version" == "$production" ]]; then
        {
            echo "Production stays on $version."
            echo
            switch_text "$database" "$current"
            echo
            deploys_text "$version"
        } > "$work/text.md"
    elif [[ -n "$production" ]] && is_newer "$production" "$version"; then
        compare_migrations "$work" || exit 1
        lost="$(migrations_beyond "$work/new-migrations" "$work/old-migrations")"
        [[ -z "$lost" || -n "$switches" ]] || die "going back to $version takes a restore of the database, so no pull request was opened.
skali refuses a database with migrations it does not know (ADR 0027), and these lie between
$version and $production, which production runs now:
$lost
First restore to a time before they were applied, with 'just db-restore $SKALI_PRODUCTION_DEPLOYMENT --to \"<time>\"',
then run 'just deploy $version --database <the new database>'."
        older_text "$version" "$production" > "$work/text.md" || die "the text could not be written"
        [[ -z "$switches" ]] || { echo && switch_text "$database" "$current"; } >> "$work/text.md"
    else
        version_text "$version" "$production" "$work" > "$work/text.md" || die "the text could not be written"
        [[ -z "$switches" ]] || { echo && switch_text "$database" "$current"; } >> "$work/text.md"
    fi

    title="$(version_title "$version")${switches:+, database $database}"
    pulls="$(version_pulls)" || exit 1
    open="$(open_pull "$pulls")"
    if says "$open" "$title" "$work"; then
        echo "the version pull request already moves production to $version: $(jq -r .url <<< "$open")"
        return 0
    fi
    url="$(propose "$title" "$work" "$open")" || exit 1
    echo "merging the version pull request moves production to $version${switches:+ and the database $database}: $url"
    ! work_is_on_gitea || echo "production follows GitHub: publish main there after the merge, with 'just release' in skali-factory"
)

usage="usage: deploy.sh [<version> [--database <name>] [--without-backups]]"
version="" wanted="" without_backups=""
while (($#)); do
    case "$1" in
        --database)
            [[ "${2:-}" =~ ^[a-z]([a-z0-9-]{0,40}[a-z0-9])?$ ]] || die "--database takes a database's name; $usage"
            wanted="$2"
            shift
            ;;
        --without-backups) without_backups=1 ;;
        -*) die "$usage" ;;
        "") ;;
        *)
            [[ -z "$version" ]] || die "$usage"
            version="$1"
            ;;
    esac
    shift
done
if [[ -n "$version" ]]; then
    deploy "$version" "$wanted" "$without_backups"
else
    [[ -z "$wanted$without_backups" ]] || die "$usage"
    status
fi
