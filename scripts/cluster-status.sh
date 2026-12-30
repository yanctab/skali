#!/usr/bin/env bash
# cluster-status.sh <deployment>: what runs in the namespace skali-<deployment>
# of the local cluster, whether it is healthy, and why not. A deployment is
# named after its variant, or is another one such as demo-production.
source "$(dirname "$0")/lib.sh"

deployment="${1:-}"
[[ -n "$deployment" ]] || die "usage: just status <variant>"
namespace="skali-$deployment"

in_local_deployment "$deployment"

# items <kind>: the namespace's objects of one kind, as JSON
items() { "${kube[@]}" get "$1" -o json --request-timeout=10s; }

failing=()

# line <part> <health> [what]
line() {
    case "$2" in
        "not ok" | missing) [[ " ${failing[*]} " == *" $1 "* ]] || failing+=("$1") ;;
    esac
    printf '  %-12s %-8s %s\n' "$1" "$2" "${3:-}"
}

# The lines under a part that is not healthy
detail() { sed 's/^/      | /'; }

# part <part> <jq test> <jq reason> <objects> <name>: one line for one object
part() {
    local object
    object="$(jq -c --arg name "$5" 'first(.items[] | select(.metadata.name == $name))' <<< "$4")"
    if [[ -z "$object" ]]; then
        line "$1" missing
    elif jq -e "$2" <<< "$object" > /dev/null; then
        line "$1" ok
    else
        line "$1" "not ok" "$(jq -r "$3" <<< "$object")"
    fi
}

ready='any(.status.conditions[]?; .type == "Ready" and .status == "True")'
message='[.status.conditions[]? | select(.type == "Ready") | .message][0] // .status.phase // "not ready yet"'

# The pod of an app that says why it is not healthy: the newest that is not
# ready, else the newest
troubled_pod() { # troubled_pod <app>
    jq -c --arg app "$1" '[.items[] | select(.metadata.labels["app.kubernetes.io/name"] == $app)]
        | sort_by(.metadata.creationTimestamp)
        | (map(select(any(.status.containerStatuses[]?; .ready) | not)) | last) // last // empty' <<< "$pods"
}

# The container of a pod that holds it back, as "<name> <restarts> <why>"
troubled_container() {
    jq -r 'def failed: (.state.terminated.exitCode // .lastState.terminated.exitCode // 0) != 0;
        [(.status.initContainerStatuses[]?, .status.containerStatuses[]?)
            | select((.ready | not) and (failed or .state.waiting.reason != "PodInitializing"))]
        | first // empty
        | [.name, .restartCount,
           (if .name == "migrate" and failed then "the migration fails"
            else (.state.waiting // .state.terminated // .lastState.terminated // {})
                | [.reason, .message] | map(select(. != null)) | join(": ")
                | if . == "" then "not ready" else . end end)] | @tsv' <<< "$1"
}

# events_of <object name>: the last events about it and what it made
events_of() {
    items events | jq -r --arg name "$1" '[.items[] | select(.involvedObject.name | startswith($name))]
        | sort_by(.lastTimestamp // .eventTime) | .[-5:][] | "\(.reason): \(.message)"'
}

# app <name>: one line for `api` or `site`, and why it is not healthy
app() {
    local object pod container="" restarts="" why="" name log=""
    object="$(jq -c --arg name "$1" 'first(.items[] | select(.metadata.name == $name))' <<< "$deployments")"
    if [[ -z "$object" ]]; then
        line "$1" missing
        return
    fi
    if jq -e '(.status.availableReplicas // 0) > 0 and (.status.unavailableReplicas // 0) == 0' \
        <<< "$object" > /dev/null; then
        line "$1" ok
        return
    fi
    pod="$(troubled_pod "$1")"
    if [[ -n "$pod" ]]; then
        name="$(jq -r .metadata.name <<< "$pod")"
        IFS=$'\t' read -r container restarts why <<< "$(troubled_container "$pod")" || true
    fi
    line "$1" "not ok" "${why:-not ready}"
    # what the program wrote, else what the cluster says about it
    [[ -z "$container" ]] || log="$(container_log "$name" "$container" "$restarts" --tail=10)"
    if [[ -n "$log" ]]; then
        detail <<< "$log"
    else
        events_of "${name:-$1}" | detail
    fi
}

# the last three runs of the CronJob `tick`, the newest first
ticks() {
    local cronjobs jobs runs name created health
    cronjobs="$(items cronjobs)"
    jq -e '.items | any(.metadata.name == "tick")' <<< "$cronjobs" > /dev/null || return 0
    jobs="$(items jobs)"
    runs="$(jq -r '[.items[] | select(.metadata.labels["app.kubernetes.io/name"] == "tick")]
        | sort_by(.metadata.creationTimestamp) | reverse | .[:3][]
        | [.metadata.name, .metadata.creationTimestamp,
           (if any(.status.conditions[]?; .type == "Failed" and .status == "True") then "not ok"
            elif any(.status.conditions[]?; .type == "Complete" and .status == "True") then "ok"
            else "running" end)] | @tsv' <<< "$jobs")"
    if [[ -z "$runs" ]]; then
        line tick ok "none has run yet"
        return
    fi
    local latest=1
    while IFS=$'\t' read -r name created health; do
        # an older run that failed is shown, but the tick has worked since
        if [[ -n "$latest" ]]; then
            line tick "$health" "$name $created"
            latest=""
        else
            printf '  %-12s %-8s %s\n' tick "$health" "$name $created"
        fi
        [[ "$health" != "not ok" ]] ||
            { "${kube[@]}" logs "job/$name" --all-containers --tail=5 2>&1 || true; } | detail
    done <<< "$runs"
}

# The name of the database that api connects to: that of its connection secret,
# `<name>-app`; `database` while there is no api
database_name() {
    local secret
    secret="$(jq -r '[.items[] | select(.metadata.name == "api") | .spec.template.spec.containers[]?.env[]?
        | select(.name == "SKALI_DATABASE_URL") | .valueFrom.secretKeyRef.name][0] // "database-app"' <<< "$deployments")"
    echo "${secret%-app}"
}

# backups <clusters>: the latest backup of the database and whether its log is
# being written, or that the deployment has none
backups() {
    local cluster plugin name primary archiving store_name stores made window success failed latest="" age="" made_of_it newest running under_way="" storage_down=""
    cluster="$(jq -c --arg database "$database_name" 'first(.items[] | select(.metadata.name == $database))' <<< "$1")"
    [[ -n "$cluster" ]] || return 0
    plugin="$(jq -c 'first(.spec.plugins[]? | select(.name == "barman-cloud.cloudnative-pg.io"))' <<< "$cluster")"
    if [[ -z "$plugin" ]]; then
        line backup none "this deployment has no backups"
        return
    fi
    # outside the cluster, which does not say at once that it is gone; one that
    # keeps restarting is down too
    if [[ -z "$(docker ps -q -f "name=^$SKALI_BACKUP_STORAGE\$" -f status=running)" ]]; then
        storage_down=1
        line storage "not ok" "the backup storage is down: 'just backup-storage-up $deployment' starts it"
    fi
    # the name the backups are filed under
    name="$(jq -r '.parameters.serverName // $database' --arg database "$database_name" <<< "$plugin")"
    store_name="$(jq -r .parameters.barmanObjectName <<< "$plugin")"
    archiving="$(jq -c 'first(.status.conditions[]? | select(.type == "ContinuousArchiving"))' <<< "$cluster")"

    # CloudNativePG refuses to write where another database's backups are, and
    # only the plugin's log says that this is why
    if [[ "$(jq -r .status <<< "$archiving")" == False ]]; then
        primary="$(jq -r '.status.currentPrimary // ($database + "-1")' --arg database "$database_name" <<< "$cluster")"
        if grep -q 'Expected empty archive' <<< "$(container_log "$primary" plugin-barman-cloud 0 --tail=200)"; then
            local production_flag=""
            [[ "$deployment" != demo-production && "$deployment" != "$SKALI_PRODUCTION_DEPLOYMENT" ]] ||
                production_flag=" --production"
            line backup "not ok" "the name $name is taken: the storage has another database's backups under it"
            detail <<< "They are left as they are, and this database is not backed up.
To bring the old data back, keep the storage as it is: 'just db-restore $deployment --to \"<time>\"'
restores it into a database with a new name.
Starting over without it removes this deployment's backups, once it no longer runs in the cluster:
run 'just db-backups-remove $deployment${production_flag}', then 'just cluster-up $deployment'."
            line "backup log" "not ok" "it is not being written"
            return
        fi
    fi

    stores="$(items objectstores.barmancloud.cnpg.io)"
    window="$(jq -c --arg store "$store_name" --arg name "$name" \
        'first(.items[] | select(.metadata.name == $store)).status.serverRecoveryWindow[$name] // {}' <<< "$stores")"
    success="$(jq -r '.lastSuccessfulBackupTime // ""' <<< "$window")"
    [[ -z "$success" ]] || latest="latest $(age_of "$success") old"
    made_of_it="$(items backups.postgresql.cnpg.io |
        jq -c --arg database "$database_name" '[.items[] | select(.spec.cluster.name == $database)]')"
    # the newest backup that has ended
    newest="$(jq -c '[.[] | select(.status.phase == "completed" or .status.phase == "failed")]
        | sort_by(.metadata.creationTimestamp) | last // {}' <<< "$made_of_it")"
    # when the oldest one that has not ended was made, if any; CloudNativePG names
    # no phase for one it has not looked at
    running="$(jq -r '[.[] | select(.status.phase // "" | IN("", "pending", "started", "running", "finalizing"))
        | .metadata.creationTimestamp] | min // ""' <<< "$made_of_it")"
    if [[ "$(jq -r '.status.phase // ""' <<< "$newest")" == failed ]]; then
        failed="the last one failed: $(jq -r '.status.error // "no reason given"' <<< "$newest")"
    elif jq -e '(.lastFailedBackupTime // "") > (.lastSuccessfulBackupTime // "")' <<< "$window" > /dev/null; then
        failed="the last one failed"
    fi
    if [[ -n "${failed:-}" ]]; then
        line backup "not ok" "$failed; ${latest:-there is no good one}"
    elif [[ -z "$latest" && -n "$running" ]]; then
        # as after a switch to a restored database, but not for more than an hour
        if jq -en --arg time "$running" 'now - ($time | fromdate) > 3600' > /dev/null; then
            line backup "not ok" "first backup stuck: under way for $(age_of "$running")"
        else
            under_way=1
            line backup running "the first one is under way"
        fi
    elif [[ -z "$latest" ]]; then
        line backup "not ok" "there is none yet"
    else
        line backup ok "$latest, made $success"
    fi

    # the cluster still holds what it last heard of the log
    if [[ -n "$storage_down" ]]; then
        line "backup log" "not ok" "it cannot be read while the backup storage is down"
        return
    fi
    case "$(jq -r '.status // ""' <<< "$archiving")" in
        True) line "backup log" ok "being written" ;;
        False) line "backup log" "not ok" "it is not being written: $(jq -r .message <<< "$archiving")" ;;
        *)
            if [[ -n "$under_way" ]]; then
                line "backup log" running "under way with the first backup"
            else
                line "backup log" "not ok" "none has been written yet"
            fi
            ;;
    esac
}

# age_of <time>: how long ago it was, in the largest whole unit
age_of() {
    jq -rn --arg time "$1" '((now - ($time | fromdate)) | floor) as $s
        | if $s < 3600 then "\($s / 60 | floor)m" elif $s < 172800 then "\($s / 3600 | floor)h"
          else "\($s / 86400 | floor)d" end'
}

deployments="$(items deployments)"
database="$(items clusters.postgresql.cnpg.io)"
certificates="$(items certificates.cert-manager.io)"

pods="$(items pods)"

echo "$namespace"
app api
app site
database_name="$(database_name)"
part database "$ready" "$message" "$database" "$database_name"
backups "$database"
part certificate "$ready" "$message" "$certificates" address
ticks
# a script or a scheduled job goes by the exit code
if ((${#failing[@]})); then
    list="$(printf '%s, ' "${failing[@]}")"
    echo "not healthy: ${list%, }"
    exit 1
fi
