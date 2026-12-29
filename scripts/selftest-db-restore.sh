#!/usr/bin/env bash
# Tests `just db-restore` and `just db-remove` (ADR 0035), with a copy of skali
# in a temporary repo. docker, k3d, kubectl, sops and age-keygen are stand-ins
# (system boundaries); helm renders the real chart. No cluster is needed. Part
# of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR
export GIT_AUTHOR_NAME=Ann GIT_AUTHOR_EMAIL=ann@club.example
export GIT_COMMITTER_NAME=Ann GIT_COMMITTER_EMAIL=ann@club.example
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

repo="$tmp/repo" state="$tmp/state" data="$tmp/data" origin="$tmp/origin.git"
mkdir -p "$repo" "$tmp/bin" "$data/skali"
cp -r "$skali/scripts" "$skali/deploy" "$skali/examples" "$repo/"
touch "$data/skali/kubeconfig" "$tmp/age-key"
printf 'sops_age__list_0__map_recipient=age1mine\n' > "$repo/deploy/production/secrets.enc.env"
printf 'release: v0.1.0\n' > "$repo/deploy/production/version.yaml"
git init -q -b main "$repo"
git -C "$repo" add -A
git -C "$repo" commit -qm "a club's skali"
git clone -q --bare "$repo" "$origin"
git -C "$repo" remote add origin "$origin"

cat > "$tmp/bin/age-keygen" << 'STUB'
#!/usr/bin/env bash
echo age1mine
STUB
cat > "$tmp/bin/sops" << 'STUB'
#!/usr/bin/env bash
printf 'BACKUP_STORAGE_ACCESS_KEY_ID=the-id\nBACKUP_STORAGE_SECRET_ACCESS_KEY=the-secret\n'
STUB
cat > "$tmp/bin/k3d" << 'STUB'
#!/usr/bin/env bash
echo '[{"name":"skali","serversRunning":1}]'
STUB
# the storage holds, under the name in $STATE/kept, two backups, the first ended
# 2026-12-20 03:00:05, and a log written until 2026-12-28 12:00
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
echo "docker $*" >> "$STATE/calls"
case "$*" in
    "ps "*) [[ -e "$STATE/storage-down" ]] || echo 1234 ;;
    *barman-cloud-backup-list*)
        [[ "${*: -1}" == "$(cat "$STATE/kept")" ]] || { echo '{"backups_list": []}'; exit 0; }
        echo '{"backups_list": [
            {"status": "DONE", "end_time_iso": "2026-12-20T03:00:05.896969+00:00"},
            {"status": "FAILED", "end_time_iso": null},
            {"status": "DONE", "end_time_iso": "2026-12-27T03:00:05+00:00"}]}'
        ;;
    *python3*) echo "2026-12-28T12:00:00+00:00" ;;
esac
STUB
# objects of the namespace are files $STATE/<kind>-<name>; what is applied is
# kept in $STATE/applied-<number>
cat > "$tmp/bin/kubectl" << 'STUB'
#!/usr/bin/env bash
echo "kubectl $*" >> "$STATE/calls"
all="$*" words=()
while [[ $# -gt 0 ]]; do
    case "$1" in
        --kubeconfig | -n | -o | -l | -c | -f | --field-manager) shift ;;
        --) break ;;
        -*) ;;
        *) words+=("$1") ;;
    esac
    shift
done
case "${words[0]}" in
    get)
        kind="${words[1]%%.*}" name="${words[2]:-}"
        # without a name: every object of the kind
        if [[ -z "$name" && "$kind" == cluster ]]; then
            for file in "$STATE"/cluster-*; do
                [[ ! -e "$file" ]] || echo "cluster.postgresql.cnpg.io/${file##*/cluster-}"
            done
            exit 0
        fi
        [[ -e "$STATE/$kind-$name" ]] || exit 0
        case "$all" in
            *conditions*)
                [[ ! -e "$STATE/fail-recovery" ]] || { echo ";Cluster is unrecoverable and needs manual intervention"; exit 0; }
                echo "True;Cluster in healthy state"
                ;;
            *secretKeyRef*) cat "$STATE/$kind-$name" ;;
            *currentPrimary*) echo "$name-1" ;;
            *) echo "$kind/$name" ;;
        esac
        ;;
    apply)
        manifest="$(cat)"
        number="$(($(ls "$STATE" | grep -c '^applied-') + 1))"
        printf '%s\n' "$manifest" > "$STATE/applied-$number"
        if grep -q '^kind: Cluster$' <<< "$manifest"; then
            touch "$STATE/cluster-$(sed -n 's/^  name: //p' <<< "$manifest" | head -n 1)"
        fi
        ;;
    annotate) echo "${words[*]:2}" >> "$STATE/annotated-${words[1]##*/}" ;;
    delete) rm -f "$STATE/${words[1]%%.*}-${words[2]}" ;;
    exec)
        # what follows -- goes to the program in the pod, which knows none of kubectl's flags
        [[ "$*" != *--request-timeout* ]] || { echo "psql: unrecognized option '--request-timeout'" >&2; exit 1; }
        case "$all" in
            *migration_history*) echo "calendar 2 add scores" ;;
            *"FROM skali.users"*) echo 7 ;;
            *audit_log*) echo "42 2026-12-28 09:59:00+00" ;;
        esac
        ;;
    logs)
        # the attempt that failed is the one before: CloudNativePG tries again
        if [[ "$all" == *"--previous "* || "$all" == *--previous ]]; then
            echo '{"record":{"error_severity":"FATAL","message":"recovery ended before configured recovery target was reached"}}'
        fi
        for line in $(seq 30); do echo '{"level":"info","msg":"starting up"}'; done
        ;;
esac
STUB
chmod +x "$tmp/bin/"*

# A running rehearsal on `database`, with its backups
running() {
    rm -rf "$state" && mkdir -p "$state"
    echo database > "$state/kept"
    touch "$state/cluster-database" "$state/namespace-skali-demo-production"
    echo database-app > "$state/deployment-api"
}
# The same after `just cluster-down` and `just cluster-up`: nothing of it is left
gone() {
    running
    rm "$state/cluster-database" "$state/namespace-skali-demo-production" "$state/deployment-api"
}

# db <args...>: db-restore.sh in the repo, what it says in $tmp/said
db() {
    (cd "$repo" && env STATE="$state" PATH="$tmp/bin:$PATH" XDG_DATA_HOME="$data" SOPS_AGE_KEY_FILE="$tmp/age-key" \
        scripts/db-restore.sh "$@") > "$tmp/said" 2>&1
}
said() { cat "$tmp/said"; }
says_all() {
    local text
    for text in "$@"; do
        grep -qF -- "$text" "$tmp/said" || { echo "not said: $text"; said; return 1; }
    done
}
restore() { db restore demo-production --to "2026-12-28 11:00:00+01:00" "$@"; }
# the database's manifests that were applied, in order
clusters_applied() {
    local file
    for file in $(ls "$state"/applied-* | sort -V); do
        ! grep -q '^kind: Cluster$' "$file" || echo "$file"
    done
}
new_name() { sed -n 's/^  name: //p' "$(clusters_applied | head -n 1)" | head -n 1; }
nothing_applied() { ! compgen -G "$state/applied-*" > /dev/null; }

makes_a_new_database() {
    running
    restore || { said; return 1; }
    local made name
    made="$(clusters_applied | head -n 1)" name="$(new_name)"
    [[ "$name" =~ ^database-[0-9]{14}$ ]] || { echo "name '$name'"; return 1; }
    grep -q 'targetTime: "2026-12-28T10:00:00Z"' "$made" && grep -q 'serverName: database$' "$made" &&
        grep -q "serverName: $name\$" "$made" || { cat "$made"; return 1; }
    ! grep -qE '^kubectl .*(delete|patch|replace)' "$state/calls" || { cat "$state/calls"; return 1; }
    says_all "$name" "2026-12-28T10:00:00Z (UTC)"
}
check "db-restore makes a new database with a name of its own and leaves the running one alone" makes_a_new_database

shows_what_it_holds() {
    says_all "restored to 2026-12-28T10:00:00Z (UTC)" "calendar 2 add scores" "users: 7" \
        "entries in the audit log: 42" "the last from 2026-12-28 09:59:00+00" "just deploy <version> --database $(new_name)"
}
check "db-restore shows the time, the latest migrations and the numbers of users and audit entries" shows_what_it_holds

# Argo CD and a cluster that is rebuilt go by what the chart renders
is_as_the_chart_has_it() {
    local last
    last="$(clusters_applied | tail -n 1)"
    grep -q 'localeCollate: en_US.utf8' "$last" && grep -q "serverName: $(new_name)\$" "$last" &&
        ! grep -qE 'recovery|externalClusters|argocd.argoproj.io/(instance|tracking)' "$last" || { cat "$last"; return 1; }
}
check "the restored database ends up as the chart renders it, with nothing that Argo CD tracks" is_as_the_chart_has_it

# Helm applies server-side, and refuses a field that another one has applied
applies_as_helm_does() {
    local applied
    # the secret is applied by secrets.sh, which is not the chart's
    applied="$(grep -E '^kubectl .* apply ' "$state/calls" | grep -vE -- '--field-manager=(helm|skali-secrets) ' || true)"
    [[ -z "$applied" ]] || { echo "not as Helm: $applied"; return 1; }
    [[ "$(grep -cE '^kubectl .* apply ' "$state/calls")" -ge 2 ]] || { cat "$state/calls"; return 1; }
}
check "db-restore applies the database as Helm does, so that Helm can take it over" applies_as_helm_does

# Helm removes what a chart no longer names unless the live object says to keep
# it, and one that an earlier chart installed does not say so
keeps_the_old_one_at_the_switch() {
    grep -q 'helm.sh/resource-policy=keep' "$state/annotated-database" 2> /dev/null || { cat "$state/calls"; return 1; }
}
check "db-restore marks the running database, so that Helm keeps it at the switch" keeps_the_old_one_at_the_switch

shows_no_secret() {
    ! grep -q 'the-secret' "$state/calls" "$tmp/said" || { echo "the secret shows"; return 1; }
}
check "db-restore shows no secret" shows_no_secret

refuses_a_time_without_a_zone() {
    running
    ! db restore demo-production --to "2026-12-28 11:00" || { said; return 1; }
    says_all "time zone" && nothing_applied
}
check "db-restore refuses a time without a time zone" refuses_a_time_without_a_zone

refuses_a_time_not_covered() {
    local time
    for time in 2026-12-19T00:00:00Z 2026-12-28T13:00:00Z; do
        running
        ! db restore demo-production --to "$time" || { said; return 1; }
        says_all "from 2026-12-20T03:00:06Z to at most 2026-12-28T12:00:00Z (UTC)" \
            "the last change in it can be earlier" && nothing_applied || return 1
    done
}
check "db-restore refuses a time that the backups do not cover, and says which they cover" refuses_a_time_not_covered

works_when_the_database_is_gone() {
    gone
    restore || { said; return 1; }
    grep -q 'serverName: database$' "$(clusters_applied | head -n 1)" || return 1
    grep -q '^kubectl .*create namespace skali-demo-production' "$state/calls" &&
        grep -q '"name": "backup-storage"' "$state"/applied-* && grep -q '^kind: ObjectStore$' "$state"/applied-* ||
        { cat "$state/calls"; return 1; }
}
check "db-restore works when the old database is gone, from the storage and the secrets alone" \
    works_when_the_database_is_gone

removes_a_failed_one() {
    running
    touch "$state/fail-recovery"
    ! restore || { said; return 1; }
    says_all "recovery ended before configured recovery target" "from 2026-12-20T03:00:06Z to at most" \
        "the last change in it can be earlier" &&
        [[ "$(ls "$state" | grep '^cluster-')" == cluster-database ]] || { ls "$state"; return 1; }
}
check "db-restore removes a database that could not be restored, and no other" removes_a_failed_one

# with --from, the database in use is another one than that restored from
names_the_one_in_use() {
    running
    echo database-old > "$state/kept"
    touch "$state/cluster-database-old"
    restore --from database-old || { said; return 1; }
    says_all "the database in use, database, is as it was" &&
        ! grep -qF "database-old is as it was" "$tmp/said" || { said; return 1; }
}
check "db-restore --from names the database in use as the one left as it was" names_the_one_in_use

refuses_the_one_in_use() {
    running
    ! db remove demo-production database || { said; return 1; }
    says_all "in use" && [[ -e "$state/cluster-database" ]]
}
check "db-remove refuses the database in use" refuses_the_one_in_use

# merged but not yet taken up by Argo CD: api still has the old one
refuses_the_one_git_names() {
    running
    touch "$state/cluster-database-new"
    printf 'release: v0.1.0\ndatabase: database-new\n' > "$repo/deploy/production/version.yaml"
    git -C "$repo" commit -qam switch
    git -C "$origin" fetch -q "$repo" main:main
    ! db remove demo-production database-new || { said; return 1; }
    ! db remove demo-production database || { said; return 1; }
    echo database-new-app > "$state/deployment-api"
    db remove demo-production database || { said; return 1; }
    [[ ! -e "$state/cluster-database" && -e "$state/cluster-database-new" ]] || { ls "$state"; return 1; }
}
check "db-remove removes the old database, and refuses the one that api or git names" refuses_the_one_git_names

if ((failed)); then
    echo "$failed selftest check(s) failed."
    exit 1
fi
