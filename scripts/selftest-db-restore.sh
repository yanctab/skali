#!/usr/bin/env bash
# Tests `just db-restore`, `just db-remove` and `just db-backups-remove` (ADR
# 0035), with a copy of skali in a temporary repo. docker, k3d, kubectl, sops and age-keygen are stand-ins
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

# The storage's S3, for the programs that are run with barman's image: boto3 for
# the objects in $STATE/objects, a line each with the key and when it was written.
# It lists two a page, and knows nothing about removing a bucket
mkdir -p "$tmp/fake"
cat > "$tmp/fake/boto3.py" << 'FAKE'
import datetime, os

path = os.environ["STATE"] + "/objects"


def lines():
    with open(path) as f:
        return [line.split() for line in f]


class Client:
    def get_paginator(self, name):
        assert name == "list_objects_v2"
        return self

    def paginate(self, Bucket, Prefix=""):
        assert Bucket == "skali-backups"
        found = [{"Key": k, "LastModified": datetime.datetime.fromisoformat(t)}
                 for k, t in lines() if k.startswith(Prefix)]
        for start in range(0, len(found), 2):
            yield {"Contents": found[start:start + 2]}
        if not found:
            yield {}

    def delete_object(self, Bucket, Key):
        assert Bucket == "skali-backups"
        kept = [line for line in lines() if line[0] != Key]
        with open(path, "w") as f:
            f.writelines(f"{k} {t}\n" for k, t in kept)


def client(service, endpoint_url):
    assert service == "s3" and endpoint_url == "http://skali-backup-storage:9000"
    return Client()
FAKE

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
[[ ! -e "$STATE/cluster-stopped" ]] || { echo '[{"name":"skali","serversRunning":0}]'; exit 0; }
echo '[{"name":"skali","serversRunning":1}]'
STUB
# the storage holds, under the name in $STATE/kept, two backups, the first ended
# 2026-12-20 03:00:05, and a log written until 2026-12-28 12:00. With
# $STATE/one-backup it holds the first alone, and the log was last written at the
# time in that file, never when the file is empty
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
echo "docker $*" >> "$STATE/calls"
case "$*" in
    "ps "*) [[ -e "$STATE/storage-down" ]] || echo 1234 ;;
    "volume ls "*) echo skali-backup-storage ;;
    *"--entrypoint find"*)
        # the volume holds a folder for each object: /data/<bucket>/<key>/xl.meta
        [[ "$*" =~ /data/skali-backups/([^*]*)\* ]]
        ! grep -q "^${BASH_REMATCH[1]}" "$STATE/objects" || echo /data/found/xl.meta
        ;;
    *barman-cloud-backup-list*)
        [[ "${*: -1}" == "$(cat "$STATE/kept")" ]] || { echo '{"backups_list": []}'; exit 0; }
        [[ ! -e "$STATE/one-backup" ]] || { echo '{"backups_list": [{"status": "DONE",
            "backup_id": "20261220T030000", "end_time_iso": "2026-12-20T03:00:05.896969+00:00"}]}'; exit 0; }
        echo '{"backups_list": [
            {"status": "DONE", "backup_id": "20261220T030000",
                "end_time_iso": "2026-12-20T03:00:05.896969+00:00"},
            {"status": "FAILED", "end_time_iso": null},
            {"status": "DONE", "backup_id": "20261227T030000", "end_time_iso": "2026-12-27T03:00:05+00:00"}]}'
        ;;
    *python3*)
        [[ ! -e "$STATE/one-backup" ]] || { cat "$STATE/one-backup"; exit 0; }
        [[ -e "$STATE/objects" ]] || { echo "2026-12-28T12:00:00+00:00"; exit 0; }
        while [[ "$1" != -c ]]; do shift; done
        PYTHONPATH="$STATE/../fake" PYTHONDONTWRITEBYTECODE=1 exec python3 "$@"
        ;;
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
        if [[ -z "$name" ]]; then
            [[ "$kind" != deployment ]] || words[1]=deployment.apps
            for file in "$STATE/$kind"-*; do
                [[ ! -e "$file" ]] || echo "${words[1]}/${file##*/$kind-}"
            done
            exit 0
        fi
        [[ -e "$STATE/$kind-$name" ]] || exit 0
        case "$all" in
            *conditions*)
                [[ ! -e "$STATE/fail-recovery" ]] &&
                    ! { [[ -e "$STATE/no-later-change" ]] && grep -q targetTime "$STATE/recovery-$name"; } ||
                    { echo ";Cluster is unrecoverable and needs manual intervention"; exit 0; }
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
            name="$(sed -n 's/^  name: //p' <<< "$manifest" | head -n 1)"
            touch "$STATE/cluster-$name"
            printf '%s\n' "$manifest" > "$STATE/recovery-$name"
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
            if [[ -e "$STATE/no-later-change" ]]; then
                changed="$(cat "$STATE/no-later-change")"
                [[ -z "$changed" ]] ||
                    echo '{"record":{"error_severity":"LOG","message":"last completed transaction was at log time '"$changed"'"}}'
                echo '{"record":{"error_severity":"FATAL","message":"recovery ended before configured recovery target was reached"}}'
            else
                echo '{"record":{"error_severity":"FATAL","message":"could not locate a valid checkpoint record"}}'
            fi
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

# Helm and Argo CD keep an annotation that they did not apply themselves
says_where_it_came_from() {
    local noted="$state/annotated-$(new_name)"
    grep -qF 'skali/restored-from=database skali/restored-to=2026-12-28T10:00:00Z' "$noted" 2> /dev/null ||
        { cat "$state/calls"; return 1; }
    ! grep -q 'skali/restored' "$state"/applied-* || { grep 'skali/restored' "$state"/applied-*; return 1; }
}
check "the restored database says which database it was restored from, and to what time" says_where_it_came_from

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
            "the last change in it can be earlier" "the database holds the data as of that change" &&
            ! grep -qF "cannot be restored to" "$tmp/said" && nothing_applied || return 1
    done
}
check "db-restore refuses a time that the backups do not cover, and says which they cover" refuses_a_time_not_covered

# The script has said what is wrong: just's "recipe failed" line would only name
# a line of skali.just. The exit code stays the script's
ends_with_the_scripts_words() {
    local code=0
    cp "$skali/skali.just" "$repo/"
    printf "import 'skali.just'\n" > "$repo/justfile"
    running
    (cd "$repo" && env STATE="$state" PATH="$tmp/bin:$PATH" XDG_DATA_HOME="$data" SOPS_AGE_KEY_FILE="$tmp/age-key" \
        just db-restore demo-production --to 2026-12-19T00:00:00Z) > "$tmp/said" 2>&1 || code=$?
    [[ "$code" == 1 ]] || { echo "exit code $code"; said; return 1; }
    says_all "error: the backups do not cover" || return 1
    ! grep -q 'recipe .* failed' "$tmp/said" || { said; return 1; }
}
check "just db-restore ends with the script's error, and just adds no line" ends_with_the_scripts_words

# one backup and no log written after it: only where the backup ended
one_backup() { # one_backup [when the log was last written]
    running
    echo "${1:-}" > "$state/one-backup"
}

names_the_one_moment() {
    local written time
    # none at all, and none since the backup ended
    for written in "" 2026-12-20T03:00:05+00:00; do
        for time in 2026-12-20T03:00:05Z 2026-12-28T00:00:00Z; do
            one_backup "$written"
            ! db restore demo-production --to "$time" || { said; return 1; }
            says_all "cover only 2026-12-20T03:00:06Z (UTC)" "no log has been written since" \
                "within five minutes of a change" && ! grep -qF "to at most" "$tmp/said" && nothing_applied ||
                { said; return 1; }
        done
    done
}
check "db-restore names the backup's moment as the only one while no log is written after it" names_the_one_moment

# Postgres finds no time to stop at without a later log, so the restore ends
# where the backup did
restores_the_one_moment() {
    one_backup
    db restore demo-production --to "2026-12-20T03:00:06Z" || { said; return 1; }
    local made
    made="$(clusters_applied | head -n 1)"
    grep -q 'backupID: "20261220T030000"' "$made" && grep -q 'targetImmediate: true' "$made" &&
        ! grep -q 'targetTime' "$made" || { cat "$made"; return 1; }
    says_all "restored to 2026-12-20T03:00:06Z (UTC)"
}
check "db-restore restores to the moment that it names for a backup without a later log" restores_the_one_moment

restores_to_a_time_with_a_later_log() {
    one_backup 2026-12-28T12:00:00+00:00
    restore || { said; return 1; }
    local made
    made="$(clusters_applied | head -n 1)"
    grep -q 'targetTime: "2026-12-28T10:00:00Z"' "$made" && ! grep -qE 'backupID|targetImmediate' "$made" ||
        { cat "$made"; return 1; }
}
check "db-restore restores one backup with a later log to the time asked for" restores_to_a_time_with_a_later_log

# Postgres writes its log also when nothing changes. It then finds no change to
# stop at after the time, and the log is replayed from the same backup to its end
# instead: recovers_to_the_end <backup id>
recovers_to_the_end() {
    local made
    made="$(clusters_applied | sed -n 2p)"
    [[ -n "$made" ]] && grep -q "backupID: \"$1\"" "$made" &&
        ! grep -qE 'targetTime|targetImmediate' "$made" || { said; cat ${made:+"$made"}; return 1; }
    # the one that failed is removed
    [[ "$(ls "$state" | grep -c '^cluster-')" == 2 ]] || { ls "$state"; return 1; }
}
restores_without_a_change_after_the_backup() {
    one_backup 2026-12-28T12:00:00+00:00
    touch "$state/no-later-change"
    restore || { said; return 1; }
    recovers_to_the_end 20261220T030000
}
check "db-restore restores what the backup held when the log after it has no change" \
    restores_without_a_change_after_the_backup

# the newest backup from before the time: older ones may be removed by then
restores_to_the_last_change() {
    local time backup
    while read -r time backup; do
        running
        echo "2026-12-20 09:15:00.512345+00" > "$state/no-later-change"
        db restore demo-production --to "$time" || { said; return 1; }
        recovers_to_the_end "$backup" || return 1
    done << 'TIMES'
2026-12-28T10:00:00Z 20261227T030000
2026-12-27T03:00:05Z 20261220T030000
TIMES
}
check "db-restore restores up to the last change for a time after it, from the last backup before the time" \
    restores_to_the_last_change

says_what_it_holds_then() {
    running
    echo "2026-12-28 09:15:00.512345+00" > "$state/no-later-change"
    restore || { said; return 1; }
    says_all "restored to 2026-12-28T10:00:00Z (UTC)" \
        "it holds the data as of 2026-12-28T09:15:00Z (UTC), where the last transaction in the log ended" ||
        return 1
    # without one after the backup, what the backup held
    one_backup 2026-12-28T12:00:00+00:00
    touch "$state/no-later-change"
    restore || { said; return 1; }
    says_all "it holds the data as of 2026-12-20T03:00:05Z (UTC), where its base backup ended"
}
check "db-restore says which moment the database holds when the log ends before the time" says_what_it_holds_then

says_no_earlier_moment_otherwise() {
    running
    restore || { said; return 1; }
    ! grep -qF "it holds the data as of" "$tmp/said" || { said; return 1; }
}
check "db-restore names no other moment when Postgres reaches the time" says_no_earlier_moment_otherwise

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

# after a loss, the database that was in use is not "as it was"
says_that_the_one_in_use_is_gone() {
    gone
    restore || { said; return 1; }
    says_all "The database that was in use, database, is gone from the cluster" "To switch to it:" &&
        ! grep -qF "is as it was" "$tmp/said" || { said; return 1; }
}
check "db-restore says when the database that was in use is gone, not that it is as it was" \
    says_that_the_one_in_use_is_gone

removes_a_failed_one() {
    running
    touch "$state/fail-recovery"
    ! restore || { said; return 1; }
    says_all "could not locate a valid checkpoint record" "from 2026-12-20T03:00:06Z to at most" \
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

# The club's deployment is removed from the cluster; the storage still holds its
# backups, and those of others, one of them with a name that begins alike
removed_club() {
    rm -rf "$state" && mkdir -p "$state"
    cat > "$state/objects" << 'OBJECTS'
skali-club/database/base/20261220T030000/backup.info 2026-12-20T03:00:05+00:00
skali-club/database/base/20261227T030000/data.tar.gz 2026-12-27T03:00:05+00:00
skali-club/database/wals/0000000100000000/000000010000000000000001.gz 2026-12-28T12:00:00+00:00
skali-club/database-old/base/20261201T030000/data.tar.gz 2026-12-01T03:00:05+00:00
skali-clubhouse/database/base/20261228T030000/data.tar.gz 2026-12-28T03:00:05+00:00
skali-demo-production/database/base/20261228T030000/data.tar.gz 2026-12-28T03:00:05+00:00
OBJECTS
    cp "$state/objects" "$tmp/all-objects"
}
cp "$repo/deploy/production/secrets.enc.env" "$repo/examples/club/secrets.enc.env"
nothing_removed() { diff "$tmp/all-objects" "$state/objects"; }
remove_backups() { db remove-backups "$@"; }

asks_before_it_removes() {
    local answer
    for answer in n ""; do
        removed_club
        ! remove_backups club <<< "$answer" || { said; return 1; }
        says_all "s3://skali-backups/skali-club/" "objects: 4" "newest backup: 2026-12-27T03:00:05Z" &&
            nothing_removed || return 1
    done
    removed_club
    ! remove_backups club < /dev/null || { said; return 1; }
    nothing_removed
}
check "db-backups-remove shows what it will remove, and removes nothing without a yes" asks_before_it_removes

removes_after_a_yes() {
    removed_club
    remove_backups club <<< y || { said; return 1; }
    ! grep -q '^skali-club/' "$state/objects" || { said; return 1; }
    removed_club
    remove_backups club --yes < /dev/null || { said; return 1; }
    ! grep -q '^skali-club/' "$state/objects" || { said; return 1; }
    ! grep -q 'the-secret' "$state/calls" "$tmp/said"
}
check "db-backups-remove removes them after a yes, or with --yes" removes_after_a_yes

refuses_a_running_one() {
    removed_club
    echo database-app > "$state/deployment-api"
    ! remove_backups club --yes || { said; return 1; }
    says_all "club still runs on the cluster" "deployment.apps/api" && nothing_removed
}
check "db-backups-remove refuses a deployment that still runs on the cluster" refuses_a_running_one

refuses_one_backed_up_now() {
    removed_club
    touch "$state/cluster-database"
    ! remove_backups club --yes || { said; return 1; }
    says_all "database of club is in the cluster" "cluster.postgresql.cnpg.io/database" "backed up" &&
        nothing_removed
}
check "db-backups-remove refuses a deployment whose database is in the cluster, to be backed up" \
    refuses_one_backed_up_now

# what runs cannot be told of a cluster that does not
refuses_a_stopped_cluster() {
    removed_club
    touch "$state/cluster-stopped"
    ! remove_backups club --yes || { said; return 1; }
    says_all "no local cluster that runs" && nothing_removed
}
check "db-backups-remove refuses while the cluster does not run" refuses_a_stopped_cluster

# the rehearsal of production, gone from the cluster
refuses_production_without_the_flag() {
    removed_club
    ! remove_backups demo-production --yes || { said; return 1; }
    says_all "--production" && nothing_removed || return 1
    remove_backups demo-production --production <<< n && { said; return 1; }
    nothing_removed || return 1
    remove_backups demo-production --production --yes || { said; return 1; }
    ! grep -q '^skali-demo-production/' "$state/objects" || { said; return 1; }
}
check "db-backups-remove removes demo-production's only with --production" refuses_production_without_the_flag

refuses_a_short_name_of_production() {
    removed_club
    remove_backups production --production --yes
    remove_backups demo --production --yes
    nothing_removed
}
check "db-backups-remove takes no other name for demo-production" refuses_a_short_name_of_production

# The other name that SKALI_PRODUCTION_DEPLOYMENT gives production is guarded
# alike, and demo-production stays guarded
guards_the_named_one_too() {
    local name
    for name in e2e-101 demo-production; do
        ! (export SKALI_PRODUCTION_DEPLOYMENT=e2e-101 && remove_backups "$name" --yes) || { said; return 1; }
        says_all "removed only with --production" || return 1
    done
}
check "db-backups-remove wants --production for the deployment SKALI_PRODUCTION_DEPLOYMENT names" guards_the_named_one_too

removes_only_its_own() {
    removed_club
    remove_backups club --yes || { said; return 1; }
    diff <(grep -v '^skali-club/' "$tmp/all-objects") "$state/objects" || return 1
    ! grep -qE '^docker (rm|stop|kill|volume)|^kubectl .* delete' "$state/calls" || { cat "$state/calls"; return 1; }
}
check "db-backups-remove removes that deployment's prefix only, and leaves the storage" removes_only_its_own

says_when_there_are_none() {
    removed_club
    cp "$repo/deploy/production/secrets.enc.env" "$repo/examples/company/secrets.enc.env"
    remove_backups company < /dev/null || { said; return 1; }
    says_all "no backups under s3://skali-backups/skali-company/" && nothing_removed
}
check "db-backups-remove says so when there are none" says_when_there_are_none

# `just cluster-up` makes no empty database where backups lie under its name
# (ADR 0035). The images are built by a stand-in, and helm installs nothing
repo_for_cluster_up() {
    rm -rf "$tmp/upped" && cp -r "$repo" "$tmp/upped" && cp -r "$skali/variants" "$tmp/upped/"
    printf 'backups:\n  enabled: true\n' >> "$tmp/upped/examples/club/values.yaml"
    printf '#!/usr/bin/env bash\nprintf "program=p\\nsite=s\\n"\n' > "$tmp/upped/scripts/package.sh"
}
cluster_up() {
    (cd "$tmp/upped" && env STATE="$state" PATH="$tmp/up:$tmp/bin:$PATH" XDG_DATA_HOME="$data" \
        scripts/cluster.sh up club) < /dev/null > "$tmp/said" 2>&1
}
mkdir -p "$tmp/up"
cat > "$tmp/up/helm" << STUB
#!/usr/bin/env bash
[[ "\$1" != template ]] || exec "$(command -v helm)" "\$@"
echo "helm \$*" >> "\$STATE/calls"
STUB
cat > "$tmp/up/curl" << 'STUB'
#!/usr/bin/env bash
[[ "$*" != *healthz* ]] || { echo '{"status":"ok"}'; exit 0; }
echo '<div id="root"></div>'
STUB
chmod +x "$tmp/up/"*

makes_an_empty_database_again() {
    removed_club
    repo_for_cluster_up
    ! cluster_up || { said; return 1; }
    says_all "No empty database is made over them" || return 1
    remove_backups club --yes || { said; return 1; }
    cluster_up || { said; return 1; }
    grep -q '^helm .*upgrade --install skali-club ' "$state/calls" || { said; return 1; }
}
check "after db-backups-remove, cluster-up makes a new empty database under that name" makes_an_empty_database_again

if ((failed)); then
    echo "$failed selftest check(s) failed."
    exit 1
fi
