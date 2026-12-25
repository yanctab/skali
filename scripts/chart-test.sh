#!/usr/bin/env bash
# Tests the Helm chart: it lints and renders it with the demo's values file, and
# an unknown value is refused. Run by test.sh on a full run, only in skali, so
# that a variant's CI needs no helm.
source "$(dirname "$0")/lib.sh"

command -v helm > /dev/null 2>&1 || die "helm is not installed: run 'just setup'"

chart="$SKALI_DIR/deploy/chart"
# the images have no default: cluster-up passes them
values=(-f "$SKALI_DIR/examples/demo/values.yaml" --set images.site=skali-demo-site:test)

helm lint --quiet "$chart" "${values[@]}" >&2 || die "chart: lint failed"
echo "ok   chart: lints"

helm template skali-demo "$chart" "${values[@]}" > /dev/null || die "chart: does not render"
echo "ok   chart: renders"

# refuses <value>: a misspelled value stops the install
refuses() {
    local out
    ! out="$(helm template skali-demo "$chart" "${values[@]}" --set "$1=1" 2>&1)" ||
        die "chart: the unknown value '$1' is not refused"
    grep -qF "${1##*.}" <<< "$out" || die "chart: the refusal of '$1' does not name it: $out"
}
refuses adress
refuses resources.site.limits.memroy
echo "ok   chart: refuses an unknown value"
