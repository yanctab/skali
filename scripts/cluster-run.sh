#!/usr/bin/env bash
# cluster-run.sh <variant> <args...>: runs `skali <args...>` in the running api
# container of a variant in the local cluster.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" && $# -gt 1 ]] ||
    die "usage: just cluster-run <variant> <args...>, e.g. admin create --email <email>"
shift

# the local cluster's kubeconfig only, never the user's current one
kubeconfig="$SKALI_CLUSTER_DIR/kubeconfig"
[[ -f "$kubeconfig" ]] || die "there is no local cluster: run 'just cluster-up $variant'"
command -v kubectl > /dev/null 2>&1 || die "kubectl is not installed: run 'just setup'"
kube=(kubectl --kubeconfig "$kubeconfig" -n "skali-$variant")
"${kube[@]}" get deployment api --request-timeout=10s > /dev/null ||
    die "skali-$variant is not installed in the local cluster, or the cluster does not run: run 'just cluster-up $variant'"
# the container logs JSON; for someone at a terminal the errors are plain text
exec "${kube[@]}" exec deploy/api -c api -- env SKALI_LOG_FORMAT=pretty skali "$@"
