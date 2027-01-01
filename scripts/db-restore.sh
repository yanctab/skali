#!/usr/bin/env bash
# Restores a deployment's backups to a time, into a new database next to the
# running one, removes a database that is no longer used, and removes the backups
# of a deployment that is gone (ADR 0035). The
# switch to a restored database is `just deploy --database`, or the value
# database.name in the deployment's values file.
#
#   db-restore.sh restore <deployment> --to "<time>" [--from <database>]
#   db-restore.sh remove <deployment> <database>
#   db-restore.sh remove-backups <deployment> [--yes] [--production]
source "$(dirname "$0")/lib.sh"
source "$(dirname "$0")/cluster-lib.sh"
source "$(dirname "$0")/gitea-lib.sh"
source "$(dirname "$0")/secrets-lib.sh"
source "$(dirname "$0")/version-lib.sh"

usage='usage: just db-restore <deployment> --to "<time>" [--from <database>]
       just db-remove <deployment> <database>
       just db-backups-remove <deployment> [--yes] [--production]'
storage="http://$SKALI_BACKUP_STORAGE:9000"
bucket=skali-backups

require_running_cluster() {
    local state
    state="$(cluster_state)" || exit 1
    [[ "$state" == running ]] || die "there is no local cluster that runs: run 'just cluster-up' first"
}

# set_deployment <deployment>: its namespace and release, and its values
set_deployment() {
    deployment="$1"
    values="$(deployment_values "$deployment")" || exit 1
    [[ -f "$values" ]] || die "$values is missing: there is no deployment $deployment"
    namespace="skali-$deployment"
    require docker k3d kubectl helm jq git
    require_running_cluster
}

# the flag comes first: after `exec ... --` it would go to the program in the pod
k() { kube -n "$namespace" --request-timeout=30s "$@"; }

# as Helm applies it, under Helm's name: else Helm, which cluster-up switches
# with, meets fields that another one owns, and refuses
apply() { k apply --server-side --field-manager=helm -f -; }

# render <template> [helm flags]: a template of the chart for the deployment
render() {
    local template="$1"
    shift
    helm template "$namespace" "$SKALI_DIR/deploy/chart" --namespace "$namespace" -f "$values" \
        --set-string images.program=unused --set-string images.site=unused \
        --show-only "templates/$template" "$@" || die "$values: the chart refuses these values, see above"
}

# The database that git names: the version file's for the rehearsal, which is on
# main of the repo with the releases, else the one in the values
named_in_git() {
    local from=origin version
    if [[ "$REPO_DIR" == "$SKALI_DIR" && "$deployment" == "$SKALI_PRODUCTION_DEPLOYMENT" ]]; then
        ! work_is_on_gitea || from="$(releases_url)" || exit 1
        git -C "$REPO_DIR" fetch --quiet "$from" main || die "main could not be fetched, which names the database in use"
        version="$(git -C "$REPO_DIR" show "FETCH_HEAD:$version_file" 2> /dev/null)" || true
        named_database <<< "$version"
    else
        render database.yaml | sed -n 's/^  name: //p' | head -n 1
    fi
}

# The database that api connects to; nothing while there is no api
connected() {
    local secret
    secret="$(k get deployment api --ignore-not-found -o \
        'jsonpath={.spec.template.spec.containers[0].env[?(@.name=="SKALI_DATABASE_URL")].valueFrom.secretKeyRef.name}')" ||
        die "the local cluster does not answer: run 'just status $deployment'"
    echo "${secret%-app}"
}

# in_storage <program> <args...>: runs it beside the backup storage, with the
# access from the deployment's secrets, which goes in the environment only
in_storage() {
    local program="$1"
    shift
    AWS_ACCESS_KEY_ID="$(storage_access | jq -r .ACCESS_KEY_ID)" \
        AWS_SECRET_ACCESS_KEY="$(storage_access | jq -r .ACCESS_SECRET_KEY)" AWS_DEFAULT_REGION=us-east-1 \
        docker run --rm --network "k3d-$SKALI_CLUSTER" -e AWS_ACCESS_KEY_ID -e AWS_SECRET_ACCESS_KEY \
        -e AWS_DEFAULT_REGION --entrypoint "$program" "$SKALI_BARMAN_IMAGE" "$@"
}

# The newest file under a prefix of the bucket, by when it was written
newest_written='
import sys, boto3
pages = boto3.client("s3", endpoint_url=sys.argv[1]).get_paginator("list_objects_v2")
times = [o["LastModified"] for p in pages.paginate(Bucket=sys.argv[2], Prefix=sys.argv[3]) for o in p.get("Contents", [])]
print(max(times).isoformat() if times else "")
'

require_storage() {
    [[ -n "$(docker ps -q -f "name=^$SKALI_BACKUP_STORAGE\$")" ]] ||
        die "the backup storage is not up: run 'just backup-storage-up $deployment'"
}

utc() { date -u -d "$1" +%Y-%m-%dT%H:%M:%SZ; }

# covered <database>: sets `first` and `last`, the times its backups cover, and
# `listed`, the storage's list of them. A
# restore needs a whole backup from before the time, and the log up to it. With
# one backup and no log written since, only the moment it ended can be restored:
# `first` and `last` are both that, and `only` is the backup's id, else empty.
# `last` is when the log was last written: Postgres also writes it when no
# change was made, so the last change can be earlier, which the storage does
# not tell
covered() {
    local ends written
    require_storage
    listed="$(in_storage barman-cloud-backup-list --cloud-provider aws-s3 --endpoint-url "$storage" --format json \
        "s3://$bucket/$namespace" "$1")" || die "the backup storage could not be asked, see above"
    ends="$(jq -r '.backups_list[] | select(.status == "DONE") | .end_time_iso' <<< "$listed")" ||
        die "the backup storage gave no list of backups"
    [[ -n "$ends" ]] || die "the storage has no finished backup of the database $1 of $deployment"
    written="$(in_storage python3 -c "$newest_written" "$storage" "$bucket" "$namespace/$1/wals/")" ||
        die "the backup storage could not be asked, see above"
    ends="$(while read -r end; do date -u -d "$end" +%s; done <<< "$ends" | sort -n)"
    # the first whole second after the first backup had ended
    first="$(utc "@$(($(head -n 1 <<< "$ends") + 1))")"
    last="$(utc "@$(tail -n 1 <<< "$ends")")"
    [[ -z "$written" ]] || [[ "$(utc "$written")" < "$last" ]] || last="$(utc "$written")"
    only=""
    [[ "$last" < "$first" ]] || return 0
    last="$first"
    only="$(jq -r '.backups_list[] | select(.status == "DONE") | .backup_id' <<< "$listed")"
}

# backup_before <time>: the id of the last backup in `listed` that had ended
# before the time, the one that a restore to it starts from, and when it ended
backup_before() {
    local end id to
    to="$(date -u -d "$1" +%s)"
    jq -r '.backups_list[] | select(.status == "DONE") | "\(.end_time_iso) \(.backup_id)"' <<< "$listed" |
        while read -r end id; do echo "$(date -u -d "$end" +%s) $id $end"; done |
        sort -n | awk -v to="$to" '$1 < to { found = $2 " " $3 } END { print found }'
}

# last_change <log>: when the last transaction that Postgres replayed had ended,
# if it replayed any
last_change() {
    sed -nE 's/.*"message":"last completed transaction was at log time ([^"]*)".*/\1/p' <<< "$1" | sort | tail -n 1
}

# query <pod> <sql>: rows with spaces between
query() {
    k exec "$1" -c postgres -- psql -d skali -qXtA -F ' ' -v ON_ERROR_STOP=1 -c "$2"
}

# restored <database>: waits until it is ready. Ends at once when CloudNativePG
# gives up on it, as when the time lies after the last change in the log, and the
# restore is made again without a time
restored() {
    local state end=$((SECONDS + 900))
    while ((SECONDS < end)); do
        state="$(k get cluster.postgresql.cnpg.io "$1" -o \
            'jsonpath={.status.conditions[?(@.type=="Ready")].status};{.status.phase}')" || state=""
        case "$state" in
            'True;'*) return 0 ;;
            *';Cluster is unrecoverable'*) return 1 ;;
        esac
        sleep 2
    done
    return 1
}

# logs_of <database>: what its pods have logged. CloudNativePG tries again, so
# the attempt that failed can be the one before
logs_of() {
    local previous
    for previous in --previous --previous=false; do
        k logs -l "cnpg.io/cluster=$1" --all-containers --ignore-errors --tail=-1 --prefix \
            "$previous" 2> /dev/null || true
        echo
    done
}

# why_not <log>: what Postgres said when it gave up, else the end of the log
why_not() {
    local log="$1" said
    said="$(sed -nE 's/.*"error_severity":"(FATAL|PANIC)".*"message":"([^"]*)".*/\1: \2/p' <<< "$log" | sort -u)"
    [[ -n "$said" ]] || said="$(grep . <<< "$log" | tail -n 20)"
    printf '%s\n' "$said"
}

# recover <values...>: makes a new database from the backups of $from, with a
# name of its own, which `name` is set to. When that does not work, it is removed
# again, and `log` is set to what it logged
recover() {
    local manifest
    name="database-$(date -u +%Y%m%d%H%M%S)"
    manifest="$(render database.yaml --set "database.name=$name" --set "database.restore.from=$from" \
        --set-string "database.restore.targetTime=$target" "$@")" || exit 1
    echo "restoring $from of $deployment to $target (UTC) into the new database $name; this takes some minutes"
    apply <<< "$manifest" > /dev/null || die "the database $name could not be made"
    ! restored "$name" || return 0
    log="$(logs_of "$name")"
    k delete cluster.postgresql.cnpg.io "$name" --ignore-not-found > /dev/null || true
    return 1
}

# report <database> <time> [what it holds]: what the restored database holds.
# The last is said when it holds an earlier moment than the time
report() {
    local name="$1" target="$2" held="${3:-}" pod migrations users entries newest
    pod="$(k get cluster.postgresql.cnpg.io "$name" -o 'jsonpath={.status.currentPrimary}')" &&
        migrations="$(query "$pod" "SELECT module, version, description FROM skali.migration_history
            ORDER BY applied_at DESC, module, version DESC LIMIT 5")" &&
        users="$(query "$pod" "SELECT count(*) FROM skali.users")" &&
        entries="$(query "$pod" "SELECT count(*), max(at) FROM skali.audit_log")" ||
        die "the restored database $name is there, but could not be read, see above"
    read -r entries newest <<< "$entries"
    echo "the database $name is restored to $target (UTC)"
    [[ -z "$held" ]] || echo "$held"
    echo "its latest migrations:"
    sed 's/^/  /' <<< "$migrations"
    echo "users: $users"
    echo "entries in the audit log: $entries${newest:+, the last from $newest}"
}

restore() {
    local to="" from="" wanted="${1:-}"
    shift || die "$usage"
    while (($#)); do
        case "$1" in
            --to) to="${2:-}" ;;
            --from) from="${2:-}" ;;
            *) die "$usage" ;;
        esac
        (($# > 1)) || die "$usage"
        shift 2
    done
    [[ -n "$to" ]] || die "$usage"
    [[ "$to" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}[\ T][0-9]{2}:[0-9]{2}(:[0-9]{2}(\.[0-9]+)?)?\ ?(Z|UTC|[+-][0-9]{2}:?[0-9]{2})$ ]] ||
        die "give the time with its time zone, such as \"2026-12-28 14:30:00+01:00\" or \"2026-12-28 13:30:00Z\""
    local target
    target="$(utc "$to")" || die "'$to' is no time"

    set_deployment "$wanted"
    local backed_up first last only listed in_use
    backed_up="$(backed_up_database "$namespace" "$values")" || exit 1
    [[ -n "$backed_up" ]] || die "$deployment has no backups: $values does not switch them on"
    read_storage_access "$deployment"
    in_use="$(connected)" || exit 1
    [[ -n "$in_use" ]] || in_use="$(named_in_git)" || exit 1
    [[ -n "$from" ]] || from="$in_use"
    covered "$from"
    local range="from $first to at most $last (UTC).
$last is when the log was last written, and the last change in it can be earlier: for a time
after the last change, the database holds the data as of that change"
    local earlier=". Try an earlier time"
    if [[ -n "$only" ]]; then
        range="only $first (UTC), the moment of their base
backup: no log has been written since it. Later times can be restored to once the log has been
written, within five minutes of a change"
        earlier=""
    fi
    [[ ! "$target" < "$first" && ! "$target" > "$last" ]] ||
        die "the backups do not cover $target: those of the database $from cover $range"

    # the namespace and the access to the storage, which a rebuilt cluster lacks
    "$SKALI_DIR/scripts/secrets.sh" apply "$deployment" > /dev/null || exit 1
    local found
    found="$(k get objectstore.barmancloud.cnpg.io database --ignore-not-found -o name)" ||
        die "the local cluster does not answer"
    # backup.yaml's first object only: the schedule comes with the switch
    [[ -n "$found" ]] || render backup.yaml | awk '/^---/ && found { exit } /^kind: ObjectStore$/ { found = 1 } { print }' |
        apply > /dev/null || die "the storage of the backups could not be set up in the cluster"

    # the switch must leave these behind. Helm reads it from the live object, and
    # one that an earlier chart installed lacks it; Argo CD else calls it out of step
    local each
    found="$(k get cluster.postgresql.cnpg.io -o name)" || die "the local cluster does not answer"
    for each in $found; do
        k annotate "$each" --overwrite helm.sh/resource-policy=keep \
            argocd.argoproj.io/compare-options=IgnoreExtraneous > /dev/null || die "$each could not be marked to be kept"
    done

    local name log manifest ending=() worked=1 held=""
    # Postgres fails a restore to a time that no change in the log comes after
    [[ -z "$only" ]] || ending=(--set-string "database.restore.backupID=$only")
    recover "${ending[@]}" || worked=""
    # a change that was committed after the time is what Postgres stops at: with
    # none in the log, all of it is what there was at that time
    if [[ -z "$worked" && -z "$only" && "$log" == *"recovery ended before configured recovery target was reached"* ]]; then
        echo "the log that the storage has holds no change after $target, so all of it is replayed instead"
        local backup ended at of="where the last transaction in the log ended"
        read -r backup ended <<< "$(backup_before "$target")"
        at="$(last_change "$log")"
        [[ -n "$at" ]] || at="$ended" of="where its base backup ended"
        held="it holds the data as of $(utc "$at") (UTC), $of"
        recover --set-string "database.restore.backupID=$backup" --set database.restore.toEndOfLog=true && worked=1
    fi
    if [[ -z "$worked" ]]; then
        why_not "$log" >&2
        die "the restore did not work, see above, and $name is removed again. The backups cover $range$earlier"
    fi
    # as the chart renders it, so that Argo CD or Helm can take it over at a switch
    manifest="$(render database.yaml --set "database.name=$name")" || exit 1
    apply <<< "$manifest" > /dev/null || die "$name is restored, but could not be set as the chart has it"
    # by another field manager than Helm's, so that Helm and Argo CD leave it there
    k annotate "cluster.postgresql.cnpg.io/$name" "skali/restored-from=$from" "skali/restored-to=$target" > /dev/null ||
        die "$name is restored, but could not be marked with where it came from"

    report "$name" "$target" "$held"
    local kept
    kept="$(k get cluster.postgresql.cnpg.io "$in_use" --ignore-not-found -o name)" ||
        die "$name is restored, but the local cluster does not answer"
    if [[ -n "$kept" ]]; then
        echo "Nothing uses it yet, and the database in use, $in_use, is as it was. To switch to it:"
    else
        echo "Nothing uses it yet. The database that was in use, $in_use, is gone from the cluster. To switch to it:"
    fi
    if [[ "$REPO_DIR" == "$SKALI_DIR" && "$deployment" == "$SKALI_PRODUCTION_DEPLOYMENT" ]]; then
        echo "  just deploy <version> --database $name     then merge the pull request"
    else
        echo "  set database.name to $name in $values, then 'just cluster-up $deployment'"
    fi
    echo "To remove it instead: just db-remove $deployment $name"
}

remove() {
    [[ $# -eq 2 && "$2" =~ ^[a-z]([a-z0-9-]*[a-z0-9])?$ ]] || die "$usage"
    set_deployment "$1"
    local name="$2" api git found
    found="$(k get cluster.postgresql.cnpg.io "$name" --ignore-not-found -o name)" ||
        die "the local cluster does not answer"
    [[ -n "$found" ]] || die "there is no database $name in $deployment"
    api="$(connected)" || exit 1
    git="$(named_in_git)" || exit 1
    [[ "$name" != "$api" && "$name" != "$git" ]] ||
        die "$name is the database in use (api connects to ${api:-none}, git names $git), so it is not removed"
    k delete scheduledbackup.postgresql.cnpg.io "$name" --ignore-not-found > /dev/null || die "$name was not removed"
    kube -n "$namespace" delete cluster.postgresql.cnpg.io "$name" --timeout=5m > /dev/null || die "$name was not removed"
    echo "the database $name of $deployment is removed; its backups are still in the storage"
}

# Prints how many files lie under a prefix of the bucket, and when the newest
# file of a full backup (<database>/base/) was written
backups_under='
import sys, boto3
pages = boto3.client("s3", endpoint_url=sys.argv[1]).get_paginator("list_objects_v2")
found = [o for p in pages.paginate(Bucket=sys.argv[2], Prefix=sys.argv[3]) for o in p.get("Contents", [])]
full = [o["LastModified"] for o in found if o["Key"][len(sys.argv[3]):].split("/")[1:2] == ["base"]]
print(len(found), max(full).isoformat() if full else "")
'

# One file at a time: a failure then ends it, and says which
remove_under='
import sys, boto3
s3 = boto3.client("s3", endpoint_url=sys.argv[1])
pages = s3.get_paginator("list_objects_v2").paginate(Bucket=sys.argv[2], Prefix=sys.argv[3])
for key in [o["Key"] for p in pages for o in p.get("Contents", [])]:
    s3.delete_object(Bucket=sys.argv[2], Key=key)
'

# refuse_in_use: a database in the cluster writes to the storage, and anything
# that runs there may make one again
refuse_in_use() {
    local found
    found="$(k get cluster.postgresql.cnpg.io -o name)" || die "the local cluster does not answer"
    [[ -z "$found" ]] || die "the database of $deployment is in the cluster (${found//$'\n'/, }),
and may be backed up to the storage now: its backups are not removed"
    found="$(k get deployment -o name)" || die "the local cluster does not answer"
    [[ -z "$found" ]] || die "$deployment still runs on the cluster (${found//$'\n'/, }): its backups are not removed"
}

remove_backups() {
    local wanted="" yes="" production=""
    while (($#)); do
        case "$1" in
            --yes) yes=1 ;;
            --production) production=1 ;;
            -*) die "$usage" ;;
            *)
                [[ -z "$wanted" ]] || die "$usage"
                wanted="$1"
                ;;
        esac
        shift
    done
    [[ -n "$wanted" ]] || die "$usage"
    deployment="$wanted"
    # also checks the name, which goes into the prefix
    deployment_values "$deployment" > /dev/null || exit 1
    namespace="skali-$deployment"
    # demo-production stays guarded when another deployment is named production
    [[ "$deployment" != demo-production && "$deployment" != "$SKALI_PRODUCTION_DEPLOYMENT" || -n "$production" ]] ||
        die "$deployment is the rehearsal of production: its backups are removed only with --production as well"
    require docker k3d kubectl jq
    require_running_cluster
    refuse_in_use
    read_storage_access "$deployment"
    require_storage

    # the slash ends the name: skali-club/ is not skali-clubhouse/
    local prefix="$namespace/" listed count newest answer=""
    listed="$(in_storage python3 -c "$backups_under" "$storage" "$bucket" "$prefix")" ||
        die "the backup storage could not be asked, see above"
    read -r count newest <<< "$listed"
    if [[ "$count" == 0 ]]; then
        echo "there are no backups under s3://$bucket/$prefix, so nothing is removed"
        return
    fi
    echo "the backups of $deployment, under s3://$bucket/$prefix"
    echo "objects: $count"
    echo "newest backup: $([[ -n "$newest" ]] && utc "$newest" || echo "none that is a full one")"
    if [[ -z "$yes" ]]; then
        printf 'Remove them? This cannot be undone. [y/N] '
        read -r answer || true
        [[ "$answer" =~ ^[Yy] ]] || die "nothing is removed"
    fi
    in_storage python3 -c "$remove_under" "$storage" "$bucket" "$prefix" ||
        die "not every backup under s3://$bucket/$prefix could be removed, see above"
    echo "removed the backups under s3://$bucket/$prefix"
}

case "${1:-}" in
    restore) shift && restore "$@" ;;
    remove) shift && remove "$@" ;;
    remove-backups) shift && remove_backups "$@" ;;
    *) die "$usage" ;;
esac
