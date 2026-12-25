#!/usr/bin/env bash
# cluster-run.sh <variant> <args...>: runs `skali <args...>` in the running api
# container of a variant in the local cluster.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
[[ -n "$variant" && $# -gt 1 ]] ||
    die "usage: just cluster-run <variant> <args...>, e.g. admin create --email <email>"
shift

# the local cluster's kubeconfig only, never the user's current one
kube=(kubectl --kubeconfig "$SKALI_CLUSTER_DIR/kubeconfig" -n "skali-$variant")
exec "${kube[@]}" exec deploy/api -c api -- skali "$@"
