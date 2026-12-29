# The releases, shared by release.sh and deploy.sh, and the version file and the
# pull request that changes it, which only deploy.sh writes. Sourced, not run,
# after lib.sh; deploy.sh also sources gitea-lib.sh.
#
# GITHUB_REPOSITORY  <owner>/<repo>, which gh is asked about

# the one file that says which release production runs
version_file=deploy/production/version.yaml
# the branch of the version pull request
version_branch=release/production
# the file of a release that names both images by digest
digests=images.yaml

# The published releases, one a line, the oldest first
releases() {
    local list
    list="$(gh release list --repo "$GITHUB_REPOSITORY" --exclude-drafts --exclude-pre-releases \
        --limit 1000 --json tagName)" || die "GitHub could not be asked about the releases"
    jq -r '.[].tagName' <<< "$list" | { grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' || true; } | sort -V
}

# The release a version file names, from stdin
named_release() {
    sed -n 's/^release: *//p'
}

# The program image a version file names, from stdin
named_program() {
    sed -n 's/^ *program: *"\(.*\)"$/\1/p'
}

# The database's name when neither the version file nor the values name one
default_database=database

# The database a version file names, from stdin
named_database() {
    local name
    name="$(sed -n 's/^database: *//p')"
    echo "${name:-$default_database}"
}

# The database production uses, as main has it
production_database() {
    { git -C "$REPO_DIR" show "origin/main:$version_file" 2> /dev/null || true; } | named_database
}

# knows_database_name <release>: its chart has the database's name as a value
knows_database_name() {
    git -C "$REPO_DIR" show "$1:deploy/chart/values.schema.json" 2> /dev/null |
        jq -e '.properties.database.properties | has("name")' > /dev/null 2>&1
}

# has_backups <release>: its chart can back the database up
has_backups() {
    git -C "$REPO_DIR" cat-file -e "$1:deploy/chart/templates/backup.yaml" 2> /dev/null
}

# The release production runs, as main has it; nothing before the first one
production_release() {
    git -C "$REPO_DIR" show "origin/main:$version_file" 2> /dev/null | named_release || true
}

# is_newer <version> <than>
is_newer() {
    [[ "$1" != "$2" && "$(printf '%s\n' "$1" "$2" | sort -V | tail -n 1)" == "$1" ]]
}

# migrations_of <program image>: its migrations, one a line: module, version,
# checksum and description
migrations_of() {
    local described
    described="$(describe_of "$1")" || return 1
    listed_migrations <<< "$described"
}

# describe_of <program image>: what it says it is made of, as JSON
describe_of() {
    docker run --rm "$1" describe --json || die "$1 could not list its migrations"
}

# Those lines, from such JSON on stdin
listed_migrations() {
    jq -r '({id: "skali", migrations}, .modules[]) | .id as $module | .migrations[]
        | [$module, .version, .checksum, .description] | @tsv'
}

# compare_migrations <folder with the version file>: writes the migrations of
# the images that production runs and that the file names to old-migrations and
# new-migrations in the folder
compare_migrations() {
    local image
    image="$(git -C "$REPO_DIR" show "origin/main:$version_file" | named_program)"
    migrations_of "$image" > "$1/old-migrations" || return 1
    migrations_of "$(named_program < "$1/version.yaml")" > "$1/new-migrations" || return 1
}

# migrations_beyond <list> <other list>: names the migrations of the other list
# that the first lacks, or has with another content
migrations_beyond() {
    awk -F '\t' '
        NR == FNR { known[$1 FS $2] = $3; next }
        !(($1 FS $2) in known) { print "- " $1 ": migration " $2 ", " $4; next }
        known[$1 FS $2] != $3 { print "- " $1 ": migration " $2 ", " $4 " (its content has changed)" }
    ' "$1" "$2"
}

# changes <from> <to>: what is merged after the one up to the other
changes() {
    git -C "$REPO_DIR" log --first-parent --format='- %s' "$1..$2" -- . ":(exclude)$version_file"
}

# version_text <release> <production or nothing> <folder with the version file>:
# the text of the version pull request that moves production forward
version_text() {
    local release="$1" production="$2" work="$3" added
    if [[ -z "$production" ]]; then
        echo "This is the first version of production: $release."
    else
        compare_migrations "$work" || return 1
        added="$(migrations_beyond "$work/old-migrations" "$work/new-migrations")"
        if [[ -n "$added" ]]; then
            echo "**Warning: this version has database migrations.** Going back past them means restoring"
            echo "the database (ADR 0027)."
            echo
            echo "$added"
            echo
        fi
        echo "Changes since $production, which production runs now:"
        echo
        changes "$production" "$release" || return 1
    fi
    echo
    deploys_text "$release"
}

deploys_text() { # deploys_text <release>
    if work_is_on_gitea; then
        echo "**Merging this, and then publishing \`main\` on GitHub, is what deploys $1.**"
    else
        echo "**Merging this is what deploys $1.**"
    fi
}

version_title() {
    echo "chore(release): production to $1"
}

# write_version_file <release> <folder> [database]: version.yaml in the folder,
# with the digests from the file attached to the release. The default database is
# not named, so that a release from before the value can be deployed
write_version_file() {
    gh release download "$1" --repo "$GITHUB_REPOSITORY" --pattern "$digests" --dir "$2" ||
        die "the digests of $1 could not be fetched"
    {
        echo "# What production runs. Written by 'just deploy'; merging it is what deploys."
        echo "release: $1"
        [[ "${3:-$default_database}" == "$default_database" ]] || echo "database: $3"
        cat "$2/$digests"
    } > "$2/version.yaml"
}

# Every version pull request there is and was
version_pulls() {
    if work_is_on_gitea; then
        gitea_pulls "$version_branch" || die "Gitea could not be asked about the version pull request"
        return
    fi
    gh pr list --repo "$GITHUB_REPOSITORY" --head "$version_branch" --state all --limit 100 \
        --json number,state,title,body,url || die "GitHub could not be asked about the version pull request"
}

# open_pull <list of version pull requests>: the open one, or nothing
open_pull() {
    jq -c 'first(.[] | select(.state == "OPEN")) // empty' <<< "$1"
}

# says <pull request> <title> <folder with the text>: the pull request already
# has that title and text
says() {
    [[ -n "$1" && "$(jq -r .title <<< "$1")" == "$2" && "$(jq -r .body <<< "$1")" == "$(cat "$3/text.md")" ]]
}

# version_commit <title> <folder with the version file>: main with that file,
# without touching the checkout; prints the commit
version_commit() {
    local blob tree
    export GIT_INDEX_FILE="$2/index"
    # a failed step must not leave a tree that lacks main's files
    git -C "$REPO_DIR" read-tree origin/main || return 1
    blob="$(git -C "$REPO_DIR" hash-object -w "$2/version.yaml")" || return 1
    git -C "$REPO_DIR" update-index --add --cacheinfo "100644,$blob,$version_file" || return 1
    tree="$(git -C "$REPO_DIR" write-tree)" || return 1
    git -C "$REPO_DIR" commit-tree "$tree" -p origin/main -m "$1"
}

# gitea_propose <title> <folder> <open pull request or nothing>: the same as
# propose, once the branch is there
gitea_propose() {
    local method=POST path answer
    path="repos/$(gitea_repo)/pulls"
    [[ -z "$3" ]] || { method=PATCH && path+="/$(jq -r .number <<< "$3")"; }
    answer="$(jq -n --arg title "$1" --rawfile body "$2/text.md" --arg head "$version_branch" \
        '{title: $title, body: ($body | rtrimstr("\n")), head: $head, base: "main"}' |
        gitea_api -X "$method" "$path" --input -)" || die "the version pull request was not opened or updated"
    jq -r .html_url <<< "$answer"
}

# propose <title> <folder> <open pull request or nothing>: puts version.yaml of the folder on the branch, and opens the pull request with
# the folder's text.md, or brings the open one up to date; prints its address
propose() {
    local title="$1" work="$2" open="$3" commit
    commit="$(version_commit "$title" "$work")" || die "the version file could not be committed"
    git -C "$REPO_DIR" push --quiet --force origin "$commit:refs/heads/$version_branch" ||
        die "the branch $version_branch could not be pushed"
    if work_is_on_gitea; then
        gitea_propose "$@"
        return
    fi
    if [[ -n "$open" ]]; then
        gh api -X PATCH "repos/$GITHUB_REPOSITORY/pulls/$(jq -r .number <<< "$open")" \
            -f "title=$title" -F "body=@$work/text.md" > /dev/null || die "the version pull request was not updated"
        jq -r .url <<< "$open"
    else
        gh pr create --repo "$GITHUB_REPOSITORY" --head "$version_branch" --base main \
            --title "$title" --body-file "$work/text.md" || die "the version pull request was not opened"
    fi
}
