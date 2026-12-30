#!/usr/bin/env bash
# Checks backups, restore and deploy from end to end on the local cluster, with
# the recipes a person uses, on a scratch deployment of its own: e2e-101, in the
# namespace skali-e2e-101. It says of each step whether it passed, and removes the
# deployment and its backups at the end. skali only; the README lists what it does
# differently from production.
#
#   rehearsal-check.sh [--keep]    --keep leaves the deployment there, to look at;
#                                  the next run removes it first
#
# GitHub is stood in for by a bare repo, which a git server in the cluster's
# network hands to Argo CD, and by a `gh` of this script's own, which
# `just deploy` finds before the real one.
source "$(dirname "$0")/lib.sh"
source "$(dirname "$0")/cluster-lib.sh"

deployment=e2e-101
namespace="skali-$deployment"
git_server=skali-rehearsal-git
repo_url="git://$git_server/skali.git"
admin=ann@club.example
# always this one, so that the images' build cache is used again
work="$SKALI_CLUSTER_DIR/rehearsal-check"
repo="$work/repo"
remote="$work/remote.git"
log="$SKALI_CLUSTER_DIR/rehearsal-check.log"
migration=tiles/hello/backend/migrations/9999_rehearsal_check.sql
# the releases: one from before backups, one with, and one that adds a migration
without=v0.0.1
older=v0.1.0
newer=v0.2.0

steps=(
    "two releases are built here, and one from before backups"
    "a scratch deployment with backups shows a fresh backup and its log written"
    "a release from before backups is refused without the flag"
    "Argo CD shows no secret that can be read"
    "going back past a migration takes a restore, which shows what it holds"
    "the older version runs on the restored database, with the data from before only"
    "going forward again works"
    "deleted data is restored"
    "a lost deployment comes back from the repo, the key and the storage"
    "demo and demo-production are untouched"
)
passed=0 running="" keep="" cleaning="" storage_started="" images=() password_token=""

# --- reporting ---

step() {
    [[ -z "$running" ]] || { echo "ok      $running" && passed=$((passed + 1)); }
    running="${1:-}"
    [[ -z "$running" ]] || { echo "=== $running" >> "$log"; }
}

fail() {
    echo "rehearsal-check: $*" >> "$log"
    die "$*"
}

on_exit() {
    local status=$? each
    set +e
    # it can end inside a command whose output goes to the log
    exec 1>&3 2>&4
    if ((status != 0)) && [[ -n "$running" ]]; then
        echo "FAILED  $running"
        for each in "${steps[@]:$((passed + 1))}"; do
            echo "not run $each"
        done
        echo "--- the last of $log:"
        tail -n 30 "$log"
    fi
    if [[ -n "$cleaning" && -z "$keep" ]]; then
        if clean_up >> "$log" 2>&1; then
            echo "removed the scratch deployment $deployment and its backups"
        else
            echo "not everything of $deployment could be removed: see $log" >&2
            status=1
        fi
    fi
    echo "$passed of ${#steps[@]} steps passed"
    exit "$status"
}

# --- the stand-in for GitHub ---

# A `gh` that knows what `just deploy` asks of it: the releases and their
# digests, and the version pull request, which are files under $work/github
write_gh() {
    mkdir -p "$work/bin" "$work/github/releases" "$work/github/config"
    echo '[]' > "$work/github/pulls.json"
    cat > "$work/bin/gh" << 'GH'
#!/usr/bin/env bash
set -euo pipefail
state="$(cd "$(dirname "$0")/../github" && pwd)"
value() { # value <flag> <args...>
    local flag="$1"
    shift
    while (($#)); do
        [[ "$1" != "$flag" ]] || { echo "$2" && return; }
        shift
    done
    return 1
}
change() { jq "$@" "$state/pulls.json" > "$state/pulls.new" && mv "$state/pulls.new" "$state/pulls.json"; }
case "$1 $2" in
    "repo view") echo rehearsal/skali ;;
    "release list") find "$state/releases" -mindepth 1 -maxdepth 1 -printf '%f\n' | jq -Rn '[inputs | {tagName: .}]' ;;
    "release download") cp "$state/releases/$3/images.yaml" "$(value --dir "$@")/images.yaml" ;;
    "pr list") cat "$state/pulls.json" ;;
    "pr create")
        change --arg title "$(value --title "$@")" --rawfile body "$(value --body-file "$@")" \
            '. + [{number: (length + 1), state: "OPEN", title: $title, body: ($body | rtrimstr("\n")),
                url: "stand-in pull request \(length + 1)"}]'
        jq -r '.[-1].url' "$state/pulls.json"
        ;;
    "api -X")
        title="" body=""
        for argument in "$@"; do
            case "$argument" in
                title=*) title="${argument#title=}" ;;
                body=@*) body="${argument#body=@}" ;;
            esac
        done
        change --argjson number "${4##*/}" --arg title "$title" --rawfile body "$body" \
            'map(if .number == $number then .title = $title | .body = ($body | rtrimstr("\n")) else . end)'
        ;;
    *) echo "the stand-in for gh does not know: $*" >&2 && exit 1 ;;
esac
GH
    chmod +x "$work/bin/gh"
}

# The open version pull request is approved and merged
merge_version() {
    jq -e 'any(.state == "OPEN")' "$work/github/pulls.json" > /dev/null || fail "there is no version pull request"
    git -C "$remote" update-ref refs/heads/main refs/heads/release/production
    jq 'map(if .state == "OPEN" then .state = "MERGED" else . end)' "$work/github/pulls.json" > "$work/github/pulls.new"
    mv "$work/github/pulls.new" "$work/github/pulls.json"
}

# --- the recipes, run in the scratch repo as a person runs them there ---

# The real gh, should it ever be reached, has no login
j() {
    echo "\$ just $*" >> "$log"
    (cd "$repo" && env -u SKALI_DIR -u REPO_DIR -u INVOCATION_DIR -u GH_TOKEN -u GITHUB_TOKEN \
        GH_CONFIG_DIR="$work/github/config" PATH="$work/bin:$PATH" \
        SKALI_PRODUCTION_DEPLOYMENT="$deployment" just "$@")
}

# said <command...>: runs it, keeps what it says in $work/said and in the log
said() {
    local status=0
    "$@" > "$work/said" 2>&1 || status=$?
    cat "$work/said" >> "$log"
    return "$status"
}

says() {
    grep -qF -- "$1" "$work/said" || fail "it did not say: $1"
}

# refused <text> <command...>: the command fails, says so and proposes nothing
refused() {
    local text="$1" was
    shift
    was="$(cat "$work/github/pulls.json")"
    ! said "$@" || fail "$* was not refused"
    says "$text"
    [[ "$(cat "$work/github/pulls.json")" == "$was" ]] || fail "$* changed the version pull request"
}

# --- the deployment ---

k() { kube -n "$namespace" --request-timeout=30s "$@"; }

# until_true <seconds> <what> <command...>
until_true() {
    local end=$((SECONDS + $1)) what="$2"
    shift 2
    until "$@"; do
        ((SECONDS < end)) || fail "gave up waiting for $what"
        sleep 5
    done
}

# The AppProject and the ApplicationSet of production (production.yaml), for
# this deployment and the stand-in's address
argocd_objects() {
    sed -e "s|skali-demo-production|$namespace|g" -e "s|skali-production|$namespace|g" \
        -e "s|@REPO_URL@|$repo_url|g" "$SKALI_DIR/deploy/cluster/argocd/production.yaml"
}

follow_version_file() {
    k get namespace "$namespace" > /dev/null
    argocd_objects | kube apply -f -
}

# Argo CD looks at git every few minutes: this asks it to look now
refresh() {
    kube -n argocd annotate applicationset.argoproj.io "$namespace" \
        argocd.argoproj.io/application-set-refresh=true --overwrite > /dev/null
    kube -n argocd annotate application.argoproj.io "$namespace" \
        argocd.argoproj.io/refresh=normal --overwrite > /dev/null 2>&1 || true
}

# synced <release> <database>: Argo CD runs that release on that database
synced() {
    refresh
    kube -n argocd get application.argoproj.io "$namespace" -o json 2> /dev/null |
        jq -e --arg release "$1" --arg database "$2" '.spec.source.targetRevision == $release
            and (first(.spec.source.helm.parameters[] | select(.name == "database.name")).value // "database") == $database
            and .status.sync.comparedTo.source == .spec.source and .status.sync.status == "Synced"
            and .status.operationState.phase != "Running"' > /dev/null
}

# runs <release> <database>: waits until that is what runs
runs() {
    until_true 900 "Argo CD to run $1 on the database $2" synced "$1" "$2"
    # not with k, whose timeout for one request would cut these waits short
    kube -n "$namespace" wait --for=condition=Ready "cluster.postgresql.cnpg.io/$2" --timeout=10m
    local app
    for app in api site; do
        kube -n "$namespace" rollout status "deployment/$app" --timeout=10m
    done
    [[ "$(k get deployment api -o \
        'jsonpath={.spec.template.spec.containers[0].env[?(@.name=="SKALI_DATABASE_URL")].valueFrom.secretKeyRef.name}')" == "$2-app" ]] ||
        fail "api is not connected to the database $2"
}

# deploys <release> <database> [flags]: `just deploy`, the merge, and the wait
deploys() {
    local release="$1" database="$2"
    shift 2
    said j deploy "$release" "$@"
    merge_version
    runs "$release" "$database"
}

backed_up() {
    said j status "$deployment" && grep -qE '^  backup +ok ' "$work/said" && grep -qE '^  backup log +ok ' "$work/said"
}

fresh_backup() { until_true 600 "a fresh backup and the log being written" backed_up; }

# skali <args...>: skali's own command line in the deployment, as the admin
skali() { j cluster-run "$deployment" admin "$@" --as "$admin"; }
group() { said skali groups "$1" --name "$2"; }
# has_groups <name...>, lacks_groups <name...>
has_groups() {
    said skali groups list
    local name
    for name in "$@"; do
        grep -qw -- "$name" "$work/said" || fail "the group $name is not there"
    done
}
lacks_groups() {
    said skali groups list
    local name
    for name in "$@"; do
        ! grep -qw -- "$name" "$work/said" || fail "the group $name is there"
    done
}

# The database the version file on main names
in_use() {
    local name
    name="$(git -C "$remote" show main:deploy/production/version.yaml | sed -n 's/^database: *//p')"
    echo "${name:-database}"
}

# Sets `noted`, a time with a change before it and, once the caller has made one,
# a change after it
note_time() {
    sleep 2
    noted="$(date -u '+%Y-%m-%d %H:%M:%SZ')"
    sleep 2
}

# sql <sql>: asks the database in use, as its superuser
sql() {
    local pod
    pod="$(k get cluster.postgresql.cnpg.io "$(in_use)" -o 'jsonpath={.status.currentPrimary}')"
    k exec "$pod" -c postgres -- psql -d skali -qXtA -v ON_ERROR_STOP=1 -c "$1"
}

archived() { [[ "$(sql "SELECT last_archived_wal >= '$closed' FROM pg_stat_archiver")" == t ]]; }

# The log reaches the storage when Postgres closes a part of it, at most every
# five minutes: it is closed now, so that there is no wait. Call it after the
# change that follows the noted time: a restore needs one in the log
archive_log() {
    closed="$(sql "SELECT pg_walfile_name(pg_switch_wal())")"
    until_true 420 "the log to reach the storage" archived
}

# restores <flags...>: `just db-restore` to the noted time; sets `restored`
restores() {
    said j db-restore "$deployment" --to "$noted" "$@"
    restored="$(sed -n 's/^the database \(database-[0-9]*\) is restored to .*/\1/p' "$work/said")"
    [[ -n "$restored" ]] || fail "db-restore named no restored database"
    says "its latest migrations:"
    says "users: "
    says "entries in the audit log: "
}

# What the other deployments are made of; their status changes by itself
others() {
    local each
    for each in skali-demo skali-demo-production; do
        kube -n "$each" get deployments,clusters.postgresql.cnpg.io -o json |
            jq -c '[.items[] | {name: .metadata.name, uid: .metadata.uid, spec}]'
        kube -n argocd get application.argoproj.io "$each" --ignore-not-found -o json | jq -c '.spec // empty'
    done
}

# --- making and removing it ---

# The scratch repo: this checkout's files, as a repo on GitHub with a version
# file of its own, an address of its own and no release yet
prepare_repo() {
    rm -rf "$work"
    mkdir -p "$repo"
    (cd "$SKALI_DIR" && git ls-files -co --exclude-standard -z |
        xargs -0 -I{} sh -c '[ ! -e "$1" ] || cp -P --parents --preserve=timestamps "$1" "$2"' sh {} "$repo")
    rm "$repo/.skali.json" "$repo/deploy/production/version.yaml" "$repo/deploy/chart/templates/backup.yaml"
    sed -i "s/^address: .*/address: $namespace.localhost/" "$repo/deploy/production/values.yaml"
    git init -q --bare -b main "$remote"
    git init -q -b main "$repo"
    git -C "$repo" remote add origin "$remote"
    write_gh
}

# publish <release> <message>: a release at main as the scratch repo has it
publish() {
    git -C "$repo" add -A
    git -C "$repo" -c user.name=rehearsal -c user.email="$admin" commit -q --no-verify -m "$2"
    git -C "$repo" tag "$1"
    git -C "$repo" push -q origin main "refs/tags/$1"
    mkdir -p "$work/github/releases/$1"
}

# build <release>: its images, built here and loaded into the cluster
build() {
    local program site
    build_and_load "$repo" "$repo" demo >> "$log" 2>&1
    printf 'images:\n  program: "%s"\n  site: "%s"\n' "$program" "$site" > "$work/github/releases/$1/images.yaml"
    images+=("$program" "$site")
}

releases() {
    publish "$without" "feat: from before backups"
    printf 'images:\n  program: "none"\n  site: "none"\n' > "$work/github/releases/$without/images.yaml"
    cp "$SKALI_DIR/deploy/chart/templates/backup.yaml" "$repo/deploy/chart/templates/"
    publish "$older" "feat: backups"
    build "$older"
    echo "CREATE TABLE rehearsal_check (id integer PRIMARY KEY);" > "$repo/$migration"
    publish "$newer" "feat: a table for the rehearsal check"
    build "$newer"
}

serve_repo() {
    docker build -q -t "$git_server" - >> "$log" 2>&1 << 'DOCKERFILE'
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends git && rm -rf /var/lib/apt/lists/*
DOCKERFILE
    # on the cluster's network only, as the backup storage
    docker run -d --name "$git_server" --network "k3d-$SKALI_CLUSTER" --user "$(id -u):$(id -g)" \
        -v "$remote:/srv/skali.git:ro" "$git_server" git daemon --export-all --reuseaddr --base-path=/srv /srv >> "$log"
}

# Removes what is in Argo CD and in the cluster: what a lost cluster loses of
# this deployment
remove_from_cluster() {
    kube -n argocd delete applicationset.argoproj.io "$namespace" --ignore-not-found --timeout=5m
    kube -n argocd delete application.argoproj.io "$namespace" --ignore-not-found --timeout=5m
    kube -n argocd delete appproject.argoproj.io "$namespace" --ignore-not-found --timeout=5m
    kube delete namespace "$namespace" --ignore-not-found --timeout=10m
}

clean_up() {
    local status=0 image used
    remove_from_cluster || status=1
    docker rm -f "$git_server" > /dev/null 2>&1
    j db-backups-remove "$deployment" --yes --production || status=1
    if [[ -n "$storage_started" ]]; then
        j backup-storage-down || status=1
    fi
    docker rmi "$git_server" > /dev/null 2>&1
    used="$(kube get pods -A -o 'jsonpath={.items[*].spec.containers[*].image}')"
    for image in "${images[@]}"; do
        [[ " $used " != *"$image"* ]] || continue
        docker exec "k3d-$SKALI_CLUSTER-server-0" crictl rmi "docker.io/library/$image" > /dev/null 2>&1
        docker rmi "$image" > /dev/null 2>&1
    done
    rm -rf "$work"
    return "$status"
}

# --- Argo CD's page ---

argocd_api() { # argocd_api <path>
    printf 'header = "Authorization: Bearer %s"\n' "$password_token" |
        curl -fsS --max-time 30 --cacert "$SKALI_AUTHORITY_DIR/ca.crt" -K - "https://argocd.localhost/api/v1/$1"
}

# argocd_resource <group> <version> <kind> <name>: that object of the deployment
# as Argo CD's page shows it; fails when the page cannot show it
argocd_resource() {
    argocd_api "applications/$namespace/resource?namespace=$namespace&group=$1&version=$2&kind=$3&resourceName=$4" \
        2>> "$log" | jq -er .manifest
}

# Asks Argo CD for every Secret of the deployment, as its page does, logged in
# as its admin. The production project allows no Secret, so it gives none; one
# that it does give must have its values hidden
no_secret_to_read() {
    local file="$SKALI_CLUSTER_DIR/argocd-password" names name shown given=0
    [[ -f "$file" ]] || fail "$file is missing: 'just argocd-up' writes it"
    password_token="$(jq -Rs '{username: "admin", password: rtrimstr("\n")}' "$file" |
        curl -fsS --max-time 30 --cacert "$SKALI_AUTHORITY_DIR/ca.crt" -H 'Content-Type: application/json' \
            --data @- https://argocd.localhost/api/v1/session | jq -r .token)"
    # so that a refusal below is one, and not a question asked wrongly
    argocd_resource postgresql.cnpg.io v1 Cluster database > /dev/null ||
        fail "Argo CD does not show the database, so nothing can be told about the Secrets"
    names="$(k get secrets -o 'jsonpath={.items[*].metadata.name}')"
    for name in backup-storage database-app; do
        [[ " $names " == *" $name "* ]] || fail "there is no Secret $name to ask Argo CD for"
    done
    for name in $names; do
        shown="$(argocd_resource "" v1 Secret "$name")" || continue
        given=$((given + 1))
        # hidden is a row of plus signs; no other form of a value may be there
        jq -e '([.data // {}, .stringData // {} | .[]] | all(test("^[+]*$")))
            and ((.metadata.annotations // {}) | has("kubectl.kubernetes.io/last-applied-configuration") | not)' \
            <<< "$shown" > /dev/null || fail "Argo CD shows the Secret $name"
    done
    echo "Secrets asked for: $(wc -w <<< "$names"), given with hidden values: $given" >> "$log"
    ! grep -qvE '^(#|sops_|$)|=ENC\[' <(git -C "$remote" show main:deploy/production/secrets.enc.env) ||
        fail "the repo that Argo CD reads holds a secret that is not encrypted"
}

# --- the check ---

check() {
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] || die "only skali itself has releases to rehearse with"
    require docker k3d kubectl helm jq git curl just sops age-keygen
    [[ "$(cluster_state)" == running ]] || die "there is no local cluster that runs: run 'just argocd-up' first"
    kube -n argocd get deployment argocd-repo-server > /dev/null || die "Argo CD is not there: run 'just argocd-up' first"
    mkdir -p "$SKALI_CLUSTER_DIR"
    : > "$log"
    exec 3>&1 4>&2
    trap on_exit EXIT
    trap 'exit 130' INT TERM HUP
    echo "everything it says and does is in $log"

    local before noted closed restored database
    before="$(others)"
    step "${steps[0]}"
    # an earlier run that was stopped or kept leaves a deployment behind
    prepare_repo
    cleaning=1
    remove_from_cluster >> "$log" 2>&1
    docker rm -f "$git_server" > /dev/null 2>&1 || true
    releases
    serve_repo

    step "${steps[1]}"
    if [[ -z "$(docker ps -q -f "name=^$SKALI_BACKUP_STORAGE\$" -f status=running)" ]]; then
        said j secrets-apply "$deployment"
        said j backup-storage-up "$deployment"
        storage_started=1
    fi
    said j db-backups-remove "$deployment" --yes --production
    said j secrets-apply "$deployment"
    follow_version_file >> "$log"
    deploys "$older" database >> "$log" 2>&1
    fresh_backup

    step "${steps[2]}"
    refused "--without-backups" j deploy "$without"

    step "${steps[3]}"
    no_secret_to_read

    step "${steps[4]}"
    said j cluster-run "$deployment" admin create --email "$admin"
    group create before-upgrade
    note_time
    deploys "$newer" database >> "$log" 2>&1
    group create after-upgrade
    archive_log
    refused "takes a restore of the database" j deploy "$older"
    restores

    step "${steps[5]}"
    deploys "$older" "$restored" --database "$restored" >> "$log" 2>&1
    has_groups before-upgrade
    lacks_groups after-upgrade

    step "${steps[6]}"
    deploys "$newer" "$restored" >> "$log" 2>&1
    has_groups before-upgrade

    step "${steps[7]}"
    fresh_backup
    group create deleted-by-mistake
    note_time
    group remove deleted-by-mistake
    lacks_groups deleted-by-mistake
    archive_log
    restores
    deploys "$newer" "$restored" --database "$restored" >> "$log" 2>&1
    has_groups before-upgrade deleted-by-mistake

    step "${steps[8]}"
    fresh_backup
    database="$(in_use)"
    group create before-the-loss
    note_time
    group create after-the-noted-time
    archive_log
    remove_from_cluster >> "$log" 2>&1
    # what `just argocd-up` finds first, and why it leaves production out then
    said lost_database "$deployment" "$database" || fail "the lost database $database was not noticed"
    says "just db-restore $deployment --from $database"
    said j secrets-apply "$deployment"
    restores --from "$database"
    said j deploy "$newer" --database "$restored"
    merge_version
    follow_version_file >> "$log"
    runs "$newer" "$restored" >> "$log" 2>&1
    fresh_backup
    has_groups before-upgrade deleted-by-mistake before-the-loss
    lacks_groups after-the-noted-time

    step "${steps[9]}"
    [[ "$(others)" == "$before" ]] || fail "demo or demo-production is not as it was before"
    step
}

case "${1:-}" in
    "") ;;
    --keep) keep=1 ;;
    *) die "usage: just rehearsal-check [--keep]" ;;
esac
check
