#!/usr/bin/env bash
# cluster-logs.sh <deployment>: the logs of `api` in the local cluster: of its
# migration (the init container) and of `skali serve`. For a container that
# keeps restarting they are those of the run that ended.
source "$(dirname "$0")/lib.sh"

deployment="${1:-}"
[[ -n "$deployment" ]] || die "usage: just logs <variant>"

# the local cluster's kubeconfig only, never the user's current one
export KUBECACHEDIR="$SKALI_CLUSTER_DIR/cache"
kube=(kubectl --kubeconfig "$SKALI_CLUSTER_DIR/kubeconfig" -n "skali-$deployment")

pods="$("${kube[@]}" get pods -o json --request-timeout=10s |
    jq -c '.items | map(select(.metadata.labels["app.kubernetes.io/name"] == "api"))')"
[[ "$pods" != "[]" ]] || die "api has no pod: 'just status $deployment' says why"

# one line per container: the pod, the container, its restarts when it is not
# ready, and what it waits for when it has never run
containers="$(jq -r '.[] | .metadata.name as $pod
    | (.status.initContainerStatuses[]?, .status.containerStatuses[]?)
    | [$pod, .name, (if .ready then 0 else .restartCount end),
       (if .restartCount == 0 and .state.waiting then .state.waiting.reason else "-" end)] | @tsv' <<< "$pods")"
[[ -n "$containers" ]] || die "api's containers have not started: 'just status $deployment' says why"

while IFS=$'\t' read -r pod container restarts waiting; do
    echo "=== $pod: $container"
    log="$(container_log "$pod" "$container" "$restarts")"
    if [[ -n "$log" ]]; then
        printf '%s\n' "$log"
    elif [[ "$waiting" != - ]]; then
        echo "$container has not started: $waiting"
    fi
done <<< "$containers"
