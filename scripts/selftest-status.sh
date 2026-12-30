#!/usr/bin/env bash
# Tests `just status`, `just logs` and what a failed `just cluster-up` says,
# with a copy of skali in a temporary repo. k3d, kubectl, helm and the other
# tools are stand-ins (system boundaries) that answer from files, so no cluster
# is needed. Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR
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

mkdir -p "$tmp/repo/skali" "$tmp/repo/variants" "$tmp/bin" "$tmp/data/skali"
cp -r "$skali/skali.just" "$skali/scripts" "$skali/deploy" "$tmp/repo/skali/"
printf "import 'skali/skali.just'\n" > "$tmp/repo/justfile"
printf '{"tiles": []}\n' > "$tmp/repo/variants/demo.json"
mkdir -p "$tmp/repo/deploy/demo"
printf 'address: skali-demo.localhost\n' > "$tmp/repo/deploy/demo/values.yaml"
touch "$tmp/data/skali/kubeconfig"
state="$tmp/state"

cat > "$tmp/bin/k3d" << 'STUB'
#!/usr/bin/env bash
case "$*" in
    "cluster list -o json") cat "$STATE/clusters.json" ;;
esac
STUB
# `get <kind>` prints <kind>.json, `logs <what> -c <container>` the file
# log-<what>-<container> (-previous with --previous)
cat > "$tmp/bin/kubectl" << 'STUB'
#!/usr/bin/env bash
echo "$*" >> "$STATE/kubectl-calls"
words=() container="" previous="" all=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --kubeconfig | -n | -o) shift ;;
        -c) container="-$2" && shift ;;
        --previous) previous=-previous ;;
        --all-containers) all=1 ;;
        -*) ;;
        *) words+=("$1") ;;
    esac
    shift
done
case "${words[0]}" in
    get)
        if [[ "${words[1]}" == namespace ]]; then
            [[ -f "$STATE/namespace-${words[2]}" ]] && echo "namespace/${words[2]}"
            exit 0
        fi
        if [[ "${words[1]}" == namespaces ]]; then
            for f in "$STATE"/namespace-*; do [[ -e "$f" ]] && echo "namespace/${f##*/namespace-}"; done
            exit 0
        fi
        # no Argo CD in this cluster: nothing is found
        [[ "${words[1]}" != crd ]] || exit 0
        kind="${words[1]%%.*}"; [[ "$kind" == clusters ]] && kind=database
        cat "$STATE/$kind.json" 2> /dev/null || echo '{"items":[]}'
        ;;
    logs)
        file="$STATE/log-${words[1]##*/}$container$previous"
        [[ -f "$file" ]] || { echo "Error from server (BadRequest): no log" >&2 && exit 1; }
        cat "$file"
        ;;
esac
STUB
# the storage of the backups runs, unless $STATE/storage-down is there
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
if [[ "$*" == "ps "*skali-backup-storage* && ! -e "$STATE/storage-down" ]]; then
    echo 0123abc
fi
STUB
chmod +x "$tmp/bin/"*

# cluster_just <recipe args...>: just, in the temporary repo, among the stand-ins
cluster_just() {
    (cd "$tmp/repo" && env STATE="$state" XDG_DATA_HOME="$tmp/data" PATH="$tmp/bin:$PATH" just "$@")
}

# says <line regex>...: the last command's output has a line matching each
says() {
    local pattern
    for pattern in "$@"; do
        grep -qE -- "$pattern" "$tmp/said" || { echo "no line '$pattern' in:" && cat "$tmp/said" && return 1; }
    done
}

# items <json object>...: the list kubectl answers with
items() {
    local IFS=,
    echo "{\"items\":[$*]}"
}

deployment() { # deployment <name> <available> <unavailable>
    echo "{\"metadata\":{\"name\":\"$1\"},\"status\":{\"availableReplicas\":$2,\"unavailableReplicas\":$3,\"updatedReplicas\":1}}"
}
resource() { # resource <name> <ready: True|False> <message>
    echo "{\"metadata\":{\"name\":\"$1\"},\"status\":{\"phase\":\"$3\",\"conditions\":[{\"type\":\"Ready\",\"status\":\"$2\",\"message\":\"$3\"}]}}"
}
job() { # job <name> <created> <condition: Complete|Failed>
    echo "{\"metadata\":{\"name\":\"$1\",\"creationTimestamp\":\"$2\",\"labels\":{\"app.kubernetes.io/name\":\"tick\"}},\"status\":{\"conditions\":[{\"type\":\"$3\",\"status\":\"True\"}]}}"
}

# A running cluster with a healthy skali-demo; each check changes what it needs
healthy() {
    rm -rf "$state" && mkdir -p "$state"
    echo '[{"name":"skali","serversRunning":1}]' > "$state/clusters.json"
    touch "$state/namespace-skali-demo"
    items "$(deployment api 1 0)" "$(deployment site 1 0)" > "$state/deployments.json"
    items "$(resource database True 'Cluster in healthy state')" > "$state/database.json"
    items "$(resource address True 'Certificate is up to date')" > "$state/certificates.json"
    items '{"metadata":{"name":"tick"}}' > "$state/cronjobs.json"
    items "$(job tick-2 2026-12-25T04:00:00Z Complete)" "$(job tick-1 2026-12-24T04:00:00Z Complete)" \
        > "$state/jobs.json"
}

# status_demo: `just status demo`, what it says in $tmp/said. Its exit code must
# be 0 when all is healthy and else not, whatever the check looks for
status_demo() {
    local code=0
    cluster_just status demo > "$tmp/said" 2>&1 || code=$?
    if grep -q '^not healthy:' "$tmp/said"; then
        ((code != 0)) || { echo "not healthy, but it exits 0"; cat "$tmp/said"; return 1; }
    else
        ((code == 0)) || { echo "healthy, but it exits $code"; cat "$tmp/said"; return 1; }
    fi
}

status_shows_every_part() {
    healthy
    status_demo || return 1
    says '^ +api +ok' '^ +site +ok' '^ +database +ok' '^ +certificate +ok' \
        '^ +tick +ok +tick-2 ' '^ +tick +ok +tick-1 '
}
check "just status shows api, site, database, certificate and the last ticks as healthy" status_shows_every_part

status_shows_what_is_not_healthy() {
    healthy
    items "$(deployment api 1 0)" "$(deployment site 0 1)" > "$state/deployments.json"
    items "$(resource database False 'Setting up primary')" > "$state/database.json"
    items "$(resource address False 'Issuing certificate')" > "$state/certificates.json"
    items "$(job tick-2 2026-12-25T04:00:00Z Failed)" > "$state/jobs.json"
    echo "error: tick could not reach the database" > "$state/log-tick-2"
    status_demo || return 1
    says '^ +site +not ok' '^ +database +not ok +Setting up primary' \
        '^ +certificate +not ok +Issuing certificate' '^ +tick +not ok +tick-2 ' \
        'tick could not reach the database'
}
check "just status shows each part that is not healthy, and why" status_shows_what_is_not_healthy

# the report says what is wrong; a line of just's own under it would read as if
# the recipe had broken
a_fault_ends_with_the_report() {
    healthy
    items "$(deployment api 1 0)" "$(deployment site 0 1)" > "$state/deployments.json"
    local code=0
    cluster_just status demo > "$tmp/said" 2>&1 || code=$?
    [[ $code -eq 1 && "$(tail -n 1 "$tmp/said")" == "not healthy: site" ]] ||
        { echo "it exits $code after:" && cat "$tmp/said" && return 1; }
}
check "just status ends a fault with 'not healthy', and just adds no line" a_fault_ends_with_the_report

no_backups_are_said_to_be_none() {
    healthy
    status_demo || return 1
    says '^ +backup +none +this deployment has no backups' && ! grep -q 'not healthy' "$tmp/said"
}
check "just status says that a deployment without backups has none" no_backups_are_said_to_be_none

# ago <date -d words>: such a time, as Kubernetes writes it
ago() { date -u -d "$1 ago" +%Y-%m-%dT%H:%M:%SZ; }

# backed_up <archiving: True|False>: a healthy deployment with backups, the last
# made 3 hours ago
backed_up() {
    healthy
    items "{\"metadata\":{\"name\":\"database\"},\"spec\":{\"plugins\":[{\"name\":\"barman-cloud.cloudnative-pg.io\",\"parameters\":{\"barmanObjectName\":\"database\",\"serverName\":\"database\"}}]},\"status\":{\"currentPrimary\":\"database-1\",\"conditions\":[{\"type\":\"Ready\",\"status\":\"True\"},{\"type\":\"ContinuousArchiving\",\"status\":\"$1\",\"message\":\"exit status 1\"}]}}" \
        > "$state/database.json"
    recovery_window "\"lastSuccessfulBackupTime\":\"$(ago '3 hours')\""
}
# recovery_window <fields>: what the plugin says the storage has
recovery_window() {
    items "{\"metadata\":{\"name\":\"database\"},\"status\":{\"serverRecoveryWindow\":{\"database\":{$1}}}}" \
        > "$state/objectstores.json"
}
# backup <name> <created> <phase> [error]
backup() {
    echo "{\"metadata\":{\"name\":\"$1\",\"creationTimestamp\":\"$2\"},\"spec\":{\"cluster\":{\"name\":\"database\"}},\"status\":{\"phase\":\"$3\",\"error\":\"${4:-}\"}}"
}
status_of_backups() {
    status_demo || return 1
}

status_shows_the_latest_backup_and_the_log() {
    backed_up True
    status_of_backups &&
        says '^ +backup +ok +latest 3h old' '^ +backup log +ok +being written' &&
        ! grep -q 'not healthy' "$tmp/said"
}
check "just status shows the age of the latest backup and that the log is written" \
    status_shows_the_latest_backup_and_the_log

a_storage_that_is_down_is_a_fault() {
    backed_up True
    touch "$state/storage-down"
    status_of_backups &&
        says "^ +storage +not ok +the backup storage is down: 'just backup-storage-up demo' starts it" \
            '^not healthy: storage, backup log$'
}
check "just status says that the backup storage is down, and how to start it" a_storage_that_is_down_is_a_fault

# the cluster still holds what it last heard of the log
a_storage_that_is_down_leaves_the_log_unread() {
    local archiving
    for archiving in True False; do
        backed_up "$archiving"
        touch "$state/storage-down"
        status_of_backups &&
            says '^ +backup log +not ok +it cannot be read while the backup storage is down' \
                '^not healthy: .*backup log' || { echo "with ContinuousArchiving $archiving" && return 1; }
    done
}
check "just status does not call the log written when the backup storage is down" \
    a_storage_that_is_down_leaves_the_log_unread

no_backups_need_no_storage() {
    healthy
    touch "$state/storage-down"
    status_demo || return 1
    ! grep -q 'storage' "$tmp/said"
}
check "just status says nothing of the backup storage without backups" no_backups_need_no_storage

no_backup_is_a_fault() {
    backed_up True
    recovery_window ''
    status_of_backups && says '^ +backup +not ok +there is none yet' '^not healthy: backup$'
}
check "just status shows that there is no backup as a fault" no_backup_is_a_fault

# A database that was just switched to has no backup until its first one ends.
# CloudNativePG names no phase for one it has not looked at yet
a_first_backup_under_way_is_no_fault() {
    local phase
    for phase in '' pending started running finalizing; do
        backed_up True
        recovery_window ''
        items "$(backup database-1 "$(ago '1 minute')" "$phase")" > "$state/backups.json"
        status_of_backups &&
            says '^ +backup +running +the first one is under way' &&
            ! grep -q 'not healthy' "$tmp/said" || { echo "with the phase '$phase'" && return 1; }
    done
}
check "just status says that the first backup is under way, not that it is a fault" a_first_backup_under_way_is_no_fault

# what the cluster has yet to say of the log is no fault while the first backup
# is under way; that it is not being written is one
a_log_not_heard_of_is_under_way_with_the_first_backup() {
    backed_up True
    recovery_window ''
    sed -i 's/,{"type":"ContinuousArchiving"[^}]*}//' "$state/database.json"
    items "$(backup database-1 "$(ago '1 minute')" running)" > "$state/backups.json"
    status_of_backups &&
        says '^ +backup log +running +under way with the first backup' && ! grep -q 'not healthy' "$tmp/said" || return 1
    items "$(backup database-1 "$(ago '70 minutes')" running)" > "$state/backups.json"
    status_of_backups &&
        says '^ +backup log +not ok +none has been written yet' '^not healthy: backup, backup log$' || return 1
    backed_up False
    recovery_window ''
    items "$(backup database-1 "$(ago '1 minute')" running)" > "$state/backups.json"
    status_of_backups && says '^ +backup log +not ok +it is not being written' '^not healthy: backup log$'
}
check "just status counts a log not heard of as under way during the first backup" \
    a_log_not_heard_of_is_under_way_with_the_first_backup

# the oldest one that has not ended counts: a later one that waits for it does
# not start the hour again
a_first_backup_that_takes_over_an_hour_is_a_fault() {
    backed_up True
    recovery_window ''
    items "$(backup database-1 "$(ago '50 minutes')" running)" > "$state/backups.json"
    status_of_backups && says '^ +backup +running ' || return 1
    items "$(backup database-1 "$(ago '70 minutes')" running)" \
        "$(backup database-2 "$(ago '1 minute')" pending)" > "$state/backups.json"
    status_of_backups &&
        says '^ +backup +not ok +first backup stuck: under way for 1h' '^not healthy: backup$'
}
check "just status shows a first backup that does not end within an hour as stuck" \
    a_first_backup_that_takes_over_an_hour_is_a_fault

# neither one that has ended nor one of the database that was switched away from
# counts as under way
no_backup_and_none_running_is_a_fault() {
    backed_up True
    recovery_window ''
    items "$(backup database-1 "$(ago '1 hour')" completed)" \
        "$(backup other-1 "$(ago '1 minute')" running | sed 's/"name":"database"}/"name":"other"}/')" \
        > "$state/backups.json"
    status_of_backups && says '^ +backup +not ok +there is none yet' '^not healthy: backup$'
}
check "just status shows no backup and none running as a fault" no_backup_and_none_running_is_a_fault

a_failed_backup_is_a_fault() {
    backed_up True
    items "$(backup database-1 "$(ago '1 day')" completed)" \
        "$(backup database-2 "$(ago '1 hour')" failed 'no access to the storage')" > "$state/backups.json"
    status_of_backups &&
        says '^ +backup +not ok +the last one failed: no access to the storage; latest 3h old' '^not healthy: backup$'
}
check "just status shows a failed backup as a fault, and the age of the one before" a_failed_backup_is_a_fault

a_failure_the_storage_knows_of_is_a_fault() {
    backed_up True
    recovery_window "\"lastSuccessfulBackupTime\":\"$(ago '3 hours')\",\"lastFailedBackupTime\":\"$(ago '1 hour')\""
    status_of_backups && says '^ +backup +not ok +the last one failed; latest 3h old'
}
check "just status shows a failure after the latest backup as a fault" a_failure_the_storage_knows_of_is_a_fault

a_stopped_log_is_a_fault() {
    backed_up False
    status_of_backups &&
        says '^ +backup log +not ok +it is not being written: exit status 1' '^not healthy: backup log$'
}
check "just status shows a stopped log as a fault" a_stopped_log_is_a_fault

# what the plugin logs when CloudNativePG's check refuses the place; the storage
# then holds the other database's backups, whose age must not pass for this one's
a_taken_name_is_said_with_what_to_do() {
    backed_up False
    echo 'ERROR: WAL archive check failed for server database: Expected empty archive' \
        > "$state/log-database-1-plugin-barman-cloud"
    status_of_backups &&
        says '^ +backup +not ok +the name database is taken' 'left as they are' \
            "just db-backups-remove demo'.*'just cluster-up demo" '^not healthy: backup' &&
        ! grep -q '3h old' "$tmp/said" && ! grep -q 'backup-storage-delete' "$tmp/said"
}
check "just status says that the backup name is taken, and what to do" a_taken_name_is_said_with_what_to_do

# after a switch to a restored database, everything is asked about that one
status_follows_the_databases_name() {
    backed_up True
    sed -i 's/"database"/"database-restored"/g; s/"database-1"/"database-restored-1"/' \
        "$state/database.json" "$state/objectstores.json"
    # the storage of the backups keeps its name
    sed -i 's/"barmanObjectName":"database-restored"/"barmanObjectName":"database"/' "$state/database.json"
    sed -i 's/"metadata":{"name":"database-restored"},"status":{"serverRecoveryWindow"/"metadata":{"name":"database"},"status":{"serverRecoveryWindow"/' \
        "$state/objectstores.json"
    items '{"metadata":{"name":"api"},"spec":{"template":{"spec":{"containers":[{"env":[{"name":"SKALI_DATABASE_URL","valueFrom":{"secretKeyRef":{"name":"database-restored-app","key":"uri"}}}]}]}}},"status":{"availableReplicas":1}}' \
        "$(deployment site 1 0)" > "$state/deployments.json"
    status_of_backups && says '^ +database +ok' '^ +backup +ok +latest 3h old' && ! grep -q 'not healthy' "$tmp/said"
}
check "just status follows the database that api is connected to" status_follows_the_databases_name

# pod <name> <app> <init container statuses> <container statuses>
pod() {
    echo "{\"metadata\":{\"name\":\"$1\",\"labels\":{\"app.kubernetes.io/name\":\"$2\"}},\"status\":{\"initContainerStatuses\":[$3],\"containerStatuses\":[$4]}}"
}
migrated='{"name":"migrate","ready":true,"restartCount":0,"state":{"terminated":{"exitCode":0,"reason":"Completed"}}}'
migration_fails='{"name":"migrate","ready":false,"restartCount":3,"state":{"waiting":{"reason":"CrashLoopBackOff"}},"lastState":{"terminated":{"exitCode":1,"reason":"Error"}}}'
not_started='{"name":"api","ready":false,"restartCount":0,"state":{"waiting":{"reason":"PodInitializing"}}}'

a_failed_migration() {
    healthy
    items "$(deployment api 0 1)" "$(deployment site 1 0)" > "$state/deployments.json"
    items "$(pod api-1 api "$migration_fails" "$not_started")" > "$state/pods.json"
    echo "error: migration 3 of hello failed: column exists" > "$state/log-api-1-migrate"
}
status_shows_a_failed_migration() {
    a_failed_migration
    status_demo || return 1
    says '^ +api +not ok +the migration fails' 'column exists'
}
check "just status shows a failed migration as why api is down" status_shows_a_failed_migration

an_image_that_is_not_there_is_shown() {
    healthy
    items "$(deployment api 1 0)" "$(deployment site 0 1)" > "$state/deployments.json"
    items "$(pod site-1 site '' '{"name":"site","ready":false,"restartCount":0,"state":{"waiting":{"reason":"ErrImageNeverPull","message":"no such image"}}}')" \
        > "$state/pods.json"
    items '{"involvedObject":{"name":"site-1"},"reason":"Failed","message":"Error: ErrImageNeverPull"}' \
        > "$state/events.json"
    status_demo || return 1
    says '^ +site +not ok +ErrImageNeverPull: no such image' 'Failed: Error: ErrImageNeverPull'
}
check "just status shows why a part does not start, with its events" an_image_that_is_not_there_is_shown

running='{"name":"api","ready":true,"restartCount":0,"state":{"running":{}}}'
logs_of_api_and_its_migration() {
    healthy
    items "$(pod api-1 api "$migrated" "$running")" > "$state/pods.json"
    echo '{"message":"migrated"}' > "$state/log-api-1-migrate"
    echo '{"message":"listening"}' > "$state/log-api-1-api"
    cluster_just logs demo > "$tmp/said" || { cat "$tmp/said"; return 1; }
    says 'api-1.*migrate' '"migrated"' 'api-1.*api' '"listening"'
}
check "just logs prints the logs of api and of its migration" logs_of_api_and_its_migration

logs_of_a_failed_migration() {
    a_failed_migration
    echo "error: the earlier attempt" > "$state/log-api-1-migrate-previous"
    cluster_just logs demo > "$tmp/said" || { cat "$tmp/said"; return 1; }
    says 'the earlier attempt' 'api has not started: PodInitializing'
}
check "just logs prints the migration's log when it keeps failing" logs_of_a_failed_migration

# kubectl says this, and succeeds, when the earlier run's log is removed
logs_when_the_earlier_run_is_gone() {
    a_failed_migration
    echo "unable to retrieve container logs for containerd://abc" > "$state/log-api-1-migrate-previous"
    cluster_just logs demo > "$tmp/said" || { cat "$tmp/said"; return 1; }
    says 'column exists'
}
check "just logs prints the last run's log when the one before is gone" logs_when_the_earlier_run_is_gone

logs_of_an_api_that_does_not_start() {
    healthy
    items "$(pod api-1 api "$migrated" \
        '{"name":"api","ready":false,"restartCount":4,"state":{"waiting":{"reason":"CrashLoopBackOff"}}}')" \
        > "$state/pods.json"
    echo "error: SKALI_PUBLIC_URL is not a URL" > "$state/log-api-1-api-previous"
    cluster_just logs demo > "$tmp/said" || { cat "$tmp/said"; return 1; }
    says 'SKALI_PUBLIC_URL is not a URL'
}
check "just logs prints why an api that keeps restarting does not start" logs_of_an_api_that_does_not_start

# The other tools of `just cluster-up`; helm fails for the release named in
# helm-fails, and package.sh, which builds the images, is a stand-in too. The
# chart is rendered by the real helm, which needs no cluster for it.
REAL_HELM="$(command -v helm)"
export REAL_HELM
for tool in openssl curl; do
    printf '#!/usr/bin/env bash\n' > "$tmp/bin/$tool"
done
cat > "$tmp/bin/helm" << 'STUB'
#!/usr/bin/env bash
[[ "$1" != template ]] || exec "$REAL_HELM" "$@"
if [[ -f "$STATE/helm-fails" && " $* " == *" --install $(cat "$STATE/helm-fails") "* ]]; then
    echo "Error: context deadline exceeded" >&2
    exit 1
fi
# what an install of skali-demo would apply: the same files and values, rendered
if [[ " $* " == *" --install skali-demo "* ]]; then
    while [[ "$1" != --install ]]; do shift; done
    values=()
    for ((i = 4; i <= $#; i++)); do
        case "${!i}" in
            -f | --set | --set-string | --set-json) next=$((i + 1)) && values+=("${!i}" "${!next}") ;;
        esac
    done
    "$REAL_HELM" template "$2" "$3" "${values[@]}" > "$STATE/rendered.yaml"
fi
STUB
chmod +x "$tmp/bin/"*
printf '#!/usr/bin/env bash\necho program=skali-demo:test\necho site=skali-demo-site:test\n' \
    > "$tmp/repo/skali/scripts/package.sh"
mkdir -p "$tmp/data/skali/authority"
touch "$tmp/data/skali/authority/ca.crt" "$tmp/data/skali/authority/ca.key"

# fails_to_install <release>: `just cluster-up demo` when this release does not install
fails_to_install() {
    echo "$1" > "$state/helm-fails"
    ! cluster_just cluster-up demo > "$tmp/said" 2>&1 || { echo "cluster-up succeeded" && return 1; }
}
a_failed_install_says_where_to_look() {
    a_failed_migration
    fails_to_install skali-demo || return 1
    says 'skali-demo did not install, not healthy: api' 'column exists' 'just status demo.*just logs demo'
}
check "a failed install names the failing part, shows its log and points to status and logs" \
    a_failed_install_says_where_to_look

# helm gives up with "context deadline exceeded" when its time runs out
an_install_that_runs_out_of_time_names_the_tick() {
    healthy
    fails_to_install skali-demo || return 1
    says 'a running tick can be the cause' 'the update goes on by itself when the tick ends'
}
check "an install that runs out of time says that a running tick can be the cause" \
    an_install_that_runs_out_of_time_names_the_tick

a_failed_shared_tool_says_where_to_look() {
    healthy
    items '{"involvedObject":{"name":"cert-manager-1"},"reason":"Failed","message":"no such image"}' \
        > "$state/events.json"
    fails_to_install cert-manager || return 1
    says 'cert-manager did not install' 'no such image' 'just status demo.*just logs demo'
}
check "a failed install of cert-manager shows its events and points to status and logs" \
    a_failed_shared_tool_says_where_to_look

a_failed_backup_plugin_is_named() {
    healthy
    fails_to_install plugin-barman-cloud || return 1
    says 'the Barman Cloud plugin did not install'
}
check "cluster-up installs the backup plugin, and says when that fails" a_failed_backup_plugin_is_named

# What skali answers with, for the stand-in curl: the panel's start page, and
# that it is well
cat > "$tmp/bin/curl" << 'STUB'
#!/usr/bin/env bash
case "$*" in
    */api/healthz*) echo '{"status":"ok"}' ;;
    *) echo '<div id="root"></div>' ;;
esac
STUB
a_values_file_sets_the_address() {
    healthy
    printf 'address: panel.localhost\n' > "$tmp/repo/deploy/demo/values.yaml"
    cluster_just cluster-up demo > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    says '^skali is at https://panel\.localhost$'
}
check "cluster-up ends with the address of the values file, checked" a_values_file_sets_the_address

installs_mailpit() {
    healthy
    cluster_just cluster-up demo > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    says '^Mails sent here show in Mailpit at https://mailpit\.localhost$' || return 1
    grep -q -- ' apply -f .*/deploy/cluster/mailpit\.yaml$' "$state/kubectl-calls" &&
        grep -q -- ' rollout status deployment/mailpit ' "$state/kubectl-calls" ||
        { cat "$state/kubectl-calls" && return 1; }
}
check "cluster-up installs Mailpit, waits for it and shows its inbox" installs_mailpit

# smtp <variable>: how many containers have it, and with what; api's migration,
# api and tick make three
smtp() {
    grep -A1 -- "name: SKALI_SMTP_$1\$" "$state/rendered.yaml" | sed -n 's/^ *value: "\(.*\)"$/\1/p' |
        uniq -c | tr -s ' '
}
# The values file's own mail server, with a login that Mailpit would not take
points_smtp_at_mailpit() {
    healthy
    printf 'address: panel.localhost\n' > "$tmp/repo/deploy/demo/values.yaml"
    printf '%s\n' 'mail:' '  host: smtp.club.example' '  user: panel@club.example' \
        '  from: panel@club.example' '  passwordSecret:' '    name: mail' >> "$tmp/repo/deploy/demo/values.yaml"
    cp "$tmp/repo/deploy/demo/values.yaml" "$tmp/values-before"
    cluster_just cluster-up demo > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ "$(smtp HOST)" == " 3 mailpit.mailpit.svc" && "$(smtp PORT)" == " 3 1025" &&
        "$(smtp TLS)" == " 3 none" && "$(smtp FROM)" == " 3 skali@skali.localhost" &&
        "$(smtp TEST_INBOX)" == " 3 true" ]] ||
        { grep -A1 SKALI_SMTP "$state/rendered.yaml"; return 1; }
    ! grep -qE 'SKALI_SMTP_(USER|PASSWORD)' "$state/rendered.yaml" || { echo "the login was kept" && return 1; }
    cmp "$tmp/values-before" "$tmp/repo/deploy/demo/values.yaml"
}
check "cluster-up points api and tick at Mailpit, also over the values file's mail server" points_smtp_at_mailpit

# refuses <message> <recipe args...>: the recipe ends non-zero and says why,
# having asked the local cluster's kubeconfig or nothing
refuses() {
    local message="$1"
    shift
    ! cluster_just "$@" > "$tmp/said" 2>&1 || { echo "$* succeeded" && cat "$tmp/said" && return 1; }
    says "$message" || return 1
    ! grep -v -- "^--kubeconfig $tmp/data/skali/kubeconfig " "$state/kubectl-calls" 2> /dev/null ||
        { echo "kubectl was asked without the local cluster's kubeconfig" && return 1; }
}

a_missing_cluster() {
    healthy
    echo '[]' > "$state/clusters.json"
    refuses "there is no local cluster: run 'just cluster-up demo'" "$1" demo
}
a_stopped_cluster() {
    healthy
    echo '[{"name":"skali","serversRunning":0}]' > "$state/clusters.json"
    refuses "the local cluster is stopped: run 'just cluster-up demo'" "$1" demo
}
a_variant_that_is_not_installed() {
    healthy
    rm "$state/namespace-skali-demo"
    refuses "there is no deployment demo in the local cluster: run 'just cluster-up demo'" "$1" demo
}
for recipe in status logs; do
    check "just $recipe says that there is no cluster" a_missing_cluster "$recipe"
    check "just $recipe says that the cluster is stopped" a_stopped_cluster "$recipe"
    check "just $recipe says that the variant is not installed" a_variant_that_is_not_installed "$recipe"
done

# a deployment that is no variant
a_deployment_that_is_no_variant() {
    healthy
    touch "$state/namespace-skali-demo-production"
    items "$(pod api-1 api "$migrated" "$running")" > "$state/pods.json"
    echo '{"message":"listening"}' > "$state/log-api-1-api"
    cluster_just "$1" demo-production > "$tmp/said" || { cat "$tmp/said"; return 1; }
    says "$2" && grep -q -- ' -n skali-demo-production ' "$state/kubectl-calls"
}
check "just status takes a deployment that is no variant" a_deployment_that_is_no_variant status '^skali-demo-production'
check "just logs takes a deployment that is no variant" a_deployment_that_is_no_variant logs listening
no_such_deployment() {
    healthy
    refuses "there is no deployment demo-production in the local cluster \(there: demo" "$1" demo-production
}
check "just status says that there is no such deployment" no_such_deployment status
check "just logs says that there is no such deployment" no_such_deployment logs

an_unknown_deployment_gets_only_the_error() {
    healthy
    local code=0
    cluster_just status demo-production > "$tmp/said" 2>&1 || code=$?
    [[ $code -eq 1 && "$(wc -l < "$tmp/said")" -eq 1 ]] && says '^error: there is no deployment demo-production ' ||
        { echo "it exits $code after:" && cat "$tmp/said" && return 1; }
}
check "just status of an unknown deployment gives only the script's error" an_unknown_deployment_gets_only_the_error

[[ $failed -eq 0 ]] || exit 1
