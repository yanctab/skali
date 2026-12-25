#!/usr/bin/env bash
# Tests the Helm chart: it lints and renders it with the demo's values file, and
# an unknown value is refused. Run by test.sh on a full run, only in skali, so
# that a variant's CI needs no helm.
source "$(dirname "$0")/lib.sh"

command -v helm > /dev/null 2>&1 || die "helm is not installed: run 'just setup'"

chart="$SKALI_DIR/deploy/chart"
# the images have no default: cluster-up passes them
values=(-f "$SKALI_DIR/examples/demo/values.yaml" --set images.site=skali-demo-site:test
    --set images.program=skali-demo:test)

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

# rendered <template> [helm flags]: one template of the chart, as it installs
rendered() {
    local template="$1"
    shift
    helm template skali-demo "$chart" "${values[@]}" --show-only "templates/$template" "$@" ||
        die "chart: does not render $template"
}

# has <yaml> <line> <what>: the yaml has this line, at any indentation
has() {
    grep -qxF -- "$2" <(sed -E 's/^ *(- )?//' <<< "$1") || die "chart: $3 (no line '$2')"
}

# line <yaml> <line>: the number of the first such line, at any indentation
line() {
    sed -E 's/^ *(- )?//' <<< "$1" | grep -nxF -m 1 -- "$2" | cut -d : -f 1
}

api="$(rendered api.yaml)" || exit 1
has "$api" 'initContainers:' "api has no init container"
has "$api" 'args: ["migrate"]' "api does not migrate"
has "$api" 'args: ["serve"]' "api does not serve"
[[ "$(line "$api" 'initContainers:')" -lt "$(line "$api" 'args: ["migrate"]')" &&
    "$(line "$api" 'args: ["migrate"]')" -lt "$(line "$api" 'containers:')" &&
    "$(line "$api" 'containers:')" -lt "$(line "$api" 'args: ["serve"]')" ]] ||
    die "chart: api does not migrate in an init container before it serves"
echo "ok   chart: migrates before it serves"

has "$api" 'type: Recreate' "the old version of api is not stopped first"
has "$api" 'replicas: 1' "more than one api runs"
echo "ok   chart: never runs two versions at once"

routes="$(rendered ingress.yaml | awk '
    $1 == "-" && $2 == "path:" { path = $3 }
    $1 == "service:" { in_service = 1; next }
    in_service && $1 == "name:" { print path " " $2; in_service = 0 }')"
[[ "$routes" == $'/api api\n/mcp api\n/ site' ]] ||
    die "chart: /api and /mcp must go to api and the rest to site, got: $routes"
echo "ok   chart: sends /api and /mcp to api, the rest to site"

database="$(rendered database.yaml)" || exit 1
has "$database" 'encoding: UTF8' "the database's encoding is not set"
has "$database" 'localeCollate: en_US.utf8' "the database's collation is not set"
has "$database" 'localeCType: en_US.utf8' "the database's character type is not set"
grep -qE "^ *imageName: \S+:$SKALI_POSTGRES_MAJOR\." <<< "$database" ||
    die "chart: the database is not Postgres $SKALI_POSTGRES_MAJOR, as SKALI_POSTGRES_MAJOR in lib.sh says"
echo "ok   chart: creates a Postgres $SKALI_POSTGRES_MAJOR with an explicit locale"

# Argo CD renders the chart without a cluster and applies it as it is
! grep -rqE 'helm\.sh/hook|lookup |rand(Alpha|AlphaNum|Ascii|Numeric|Bytes)|uuidv4|genCA|genSignedCert' \
    "$chart/templates" || die "chart: has an install hook, a random value or a look-up in the cluster"
echo "ok   chart: has no hooks, random values or look-ups"

refuses database.sise
refuses resources.api.limits.memroy
echo "ok   chart: refuses an unknown value of api and the database"
