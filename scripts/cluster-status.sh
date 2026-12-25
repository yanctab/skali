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

# line <part> <health> [what]
line() {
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

available='(.status.availableReplicas // 0) > 0 and (.status.unavailableReplicas // 0) == 0'
replicas='"\(.status.availableReplicas // 0) available, \(.status.unavailableReplicas // 0) not"'
ready='any(.status.conditions[]?; .type == "Ready" and .status == "True")'
message='[.status.conditions[]? | select(.type == "Ready") | .message][0] // .status.phase // "not ready yet"'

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
    while IFS=$'\t' read -r name created health; do
        line tick "$health" "$name $created"
        [[ "$health" != "not ok" ]] ||
            { "${kube[@]}" logs "job/$name" --all-containers --tail=5 2>&1 || true; } | detail
    done <<< "$runs"
}

deployments="$(items deployments)"
database="$(items clusters.postgresql.cnpg.io)"
certificates="$(items certificates.cert-manager.io)"

echo "$namespace"
part api "$available" "$replicas" "$deployments" api
part site "$available" "$replicas" "$deployments" site
part database "$ready" "$message" "$database" database
part certificate "$ready" "$message" "$certificates" address
ticks
