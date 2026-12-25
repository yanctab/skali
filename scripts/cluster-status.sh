#!/usr/bin/env bash
# cluster-status.sh <deployment>: what runs in the namespace skali-<deployment>
# of the local cluster, whether it is healthy, and why not. A deployment is
# named after its variant, or is another one such as demo-production.
source "$(dirname "$0")/lib.sh"

deployment="${1:-}"
[[ -n "$deployment" ]] || die "usage: just status <variant>"
namespace="skali-$deployment"

# the local cluster's kubeconfig only, never the user's current one
export KUBECACHEDIR="$SKALI_CLUSTER_DIR/cache"
kube=(kubectl --kubeconfig "$SKALI_CLUSTER_DIR/kubeconfig" -n "$namespace")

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

deployments="$(items deployments)"
database="$(items clusters.postgresql.cnpg.io)"
certificates="$(items certificates.cert-manager.io)"

pods="$(items pods)"

echo "$namespace"
app api
app site
part database "$ready" "$message" "$database" database
part certificate "$ready" "$message" "$certificates" address
ticks
if ((${#failing[@]})); then
    list="$(printf '%s, ' "${failing[@]}")"
    echo "not healthy: ${list%, }"
fi
