# Shared by the scripts behind the just recipes. Sourced, not run.
#
# REPO_DIR   the repo being worked on: skali itself, or a variant repo
# SKALI_DIR  where skali is: the same folder, or the `skali/` submodule
# INVOCATION_DIR  the folder `just` was invoked from

set -euo pipefail

SKALI_DIR="${SKALI_DIR:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
REPO_DIR="${REPO_DIR:-$(pwd)}"
INVOCATION_DIR="${INVOCATION_DIR:-$(pwd)}"
export SKALI_DIR REPO_DIR INVOCATION_DIR

# Less debug info, so that target/ takes less disk: line tables only, which
# still give file and line in a backtrace.
export CARGO_PROFILE_DEV_DEBUG=line-tables-only
export CARGO_PROFILE_TEST_DEBUG=line-tables-only
# Tests are built without incremental compilation: the cache takes disk and
# did not make the rebuild after an edit faster.
export CARGO_PROFILE_TEST_INCREMENTAL=false
# And none for dependencies. Cargo has no variable for this, and a variant
# repo's own Cargo.toml does not say it, so cargo gets it as an option.
SKALI_NO_DEP_DEBUG=(--config 'profile.dev.package."*".debug=false')

# The deployment that is production to the recipes: it has its files in
# deploy/production and follows the version file. It is the rehearsal; only
# `just rehearsal-check` names another, a scratch one (skali only)
SKALI_PRODUCTION_DEPLOYMENT="${SKALI_PRODUCTION_DEPLOYMENT:-demo-production}"

die() {
    echo "error: $*" >&2
    exit 1
}

is_tile_id() {
    [[ "$1" =~ ^[a-z][a-z0-9]*$ ]]
}

# The folders that can hold tiles: the repo's own, then skali's generic
# ones (the same folder when the repo is skali itself).
tile_roots() {
    echo "$REPO_DIR/tiles"
    if [[ "$SKALI_DIR" != "$REPO_DIR" ]]; then
        echo "$SKALI_DIR/tiles"
    fi
}

# Prints the folder of tile <id>. A tile id may exist in only one place.
find_tile() {
    local id="$1" found=() root
    while IFS= read -r root; do
        [[ -d "$root/$id" ]] && found+=("$root/$id")
    done < <(tile_roots)
    case ${#found[@]} in
        0) die "tile '$id' not found in: $(tile_roots | tr '\n' ' ')" ;;
        1) echo "${found[0]}" ;;
        *) die "tile id '$id' exists in more than one place: ${found[*]}" ;;
    esac
}

# The test variant that `just test` generates in a variant repo: every tile
# of the repo's variants (ADR 0029). Its files are build output.
SKALI_TEST_VARIANT=skali-test
SKALI_TEST_VARIANT_DIR="$REPO_DIR/.skali/test"

# Prints the file that lists the tiles of a variant.
variant_file() {
    if [[ "$1" == "$SKALI_TEST_VARIANT" && "$REPO_DIR" != "$SKALI_DIR" ]]; then
        echo "$SKALI_TEST_VARIANT_DIR/$1.json"
    else
        echo "$REPO_DIR/variants/$1.json"
    fi
}

# Prints the tile ids listed in variants/<variant>.json, one per line: the
# top-level "tiles" list, read with jq.
variant_tiles() {
    local file list line id error
    file="$(variant_file "$1")"
    if [[ ! -f "$file" ]]; then
        [[ -f "${file%.json}.toml" ]] &&
            die "${file%.json}.toml is TOML: a variant file is now JSON, $file, as {\"tiles\": [...]}"
        die "no such variant: $file"
    fi
    require jq
    error="$(jq empty "$file" 2>&1)" || die "$file is not valid JSON: $error"
    # Each id comes with a "=" before it, so that an empty one is not lost
    list="$(jq -r -s '
        if length == 1 and (.[0] | type) == "object" and (.[0].tiles | type) == "array"
        then .[0].tiles[] | "=" + (tostring | gsub("\n"; "\\n"))
        else error("no tiles") end' "$file" 2> /dev/null)" ||
        die "$file has no top-level \"tiles\" list"
    while IFS= read -r line; do
        [[ -n "$line" ]] || continue
        id="${line#=}"
        is_tile_id "$id" || die "$file: '$id' is not a valid tile id (lowercase letters and digits, starting with a letter)"
        echo "$id"
    done <<< "$list"
}

# The tiles of a variant as a build takes them: each listed once. Both the
# program's and the page registry's generator use it, so they refuse alike.
build_tiles() {
    local tiles
    # set -e does not reach into a nested substitution
    tiles="$(variant_tiles "$1")" || exit 1
    [[ "$(sort <<< "$tiles" | uniq -d)" == "" ]] || die "variants/$1.json lists a tile more than once"
    echo "$tiles"
}

# The variants of this repo, one name per line.
variants() {
    local f
    for f in "$REPO_DIR"/variants/*.json; do
        [[ -e "$f" ]] && basename "$f" .json
    done
    return 0
}

# What `just test <target>` accepts: the repo's own tiles and crates, by folder name.
test_targets() {
    local folder
    for folder in "$REPO_DIR"/tiles/* "$REPO_DIR"/backend/crates/*; do
        if [[ -f "$folder/Cargo.toml" || -f "$folder/backend/Cargo.toml" || -f "$folder/frontend/package.json" ]]; then
            basename "$folder"
        fi
    done
}

# The package names of the repo's own crates, one per line: those of its tiles,
# their offer crates (ADR 0036) and its backend crates, never skali's. For a
# variant repo, whose Cargo workspace has skali's crates too.
own_crates() {
    local manifest
    for manifest in "$REPO_DIR"/tiles/*/{backend,api}/Cargo.toml "$REPO_DIR"/backend/crates/*/Cargo.toml; do
        [[ ! -f "$manifest" ]] ||
            sed -n 's/^name[[:space:]]*=[[:space:]]*"\(.*\)"/\1/p' "$manifest" | head -n 1
    done
}

# The Postgres major version, defined here once. Scripts use it, and CI
# must run the same one (the selftest checks the workflow).
SKALI_POSTGRES_MAJOR=17
SKALI_DB_CONTAINER=skali-postgres
SKALI_DB_PORT=54329
SKALI_DB_LOCAL_URL="postgres://postgres:skali@localhost:$SKALI_DB_PORT/skali"

# Where `just dev` serves the frontend, unless SKALI_PUBLIC_URL says otherwise;
# the frontend proxies /api to the program.
SKALI_DEV_URL=http://localhost:5173

# The Node and pnpm major versions of the frontend. CI must run the same.
SKALI_NODE_MAJOR=22
SKALI_PNPM_MAJOR=10

# The tools of the local cluster; `just setup` installs these versions. kubectl
# is at most one minor version from the cluster's Kubernetes.
SKALI_K3D_VERSION=v5.9.0
SKALI_KUBECTL_VERSION=v1.36.8
SKALI_HELM_VERSION=v4.3.3
# The cluster's Kubernetes (the k3s image), and the cert-manager and the
# CloudNativePG operator in it, as their Helm charts number them
SKALI_K3S_VERSION=v1.36.8-k3s1
SKALI_CERT_MANAGER_VERSION=v1.22.0
SKALI_CNPG_CHART_VERSION=0.30.0
# Its Barman Cloud plugin, which makes the backups, as its Helm chart numbers it
# (chart 0.9.0 has plugin v0.16.0); it needs operator 1.30 or later
SKALI_BARMAN_PLUGIN_CHART_VERSION=0.9.0
# Argo CD, as its Helm chart numbers it (chart 10.20.14 has Argo CD v3.6.7)
SKALI_ARGOCD_CHART_VERSION=10.20.14

# The checker of the GitHub workflows (lint.sh), installed by zizmor-install.sh.
# Its releases list no checksum file: these are the sha256 of the two Linux
# archives of the release on github.com/zizmorcore/zizmor.
SKALI_ZIZMOR_VERSION=v1.33.1
SKALI_ZIZMOR_SHA256_AMD64=3e6a301c7a820a2501915f5a9de8c0486da82bdec7965f068477538a98743d43
SKALI_ZIZMOR_SHA256_ARM64=aa487c792a7cbbe86e4f8dccd3b66de33b3b51813c090aaa0842d7ea08a3fc35
SKALI_ZIZMOR="$HOME/.local/bin/zizmor"

# The tools of the secrets (ADR 0035); `just setup` installs these versions.
# age publishes no checksum file: these are the sha256 of the two Linux archives
# of the release on github.com/FiloSottile/age.
SKALI_SOPS_VERSION=v3.13.3
SKALI_AGE_VERSION=v1.4.0
SKALI_AGE_SHA256_AMD64=63d2f666efd5456eff86c956449ecb322f2b6eb6c5a5af4714ebb318650867cd
SKALI_AGE_SHA256_ARM64=2d6f8a8c3eb30f365103993601a71fce71e57eeccf6a4c43c42192f899eab436

# The storage of the backups, outside the cluster (backup-storage.sh): RustFS,
# by the digest of its release's image
SKALI_RUSTFS_IMAGE=rustfs/rustfs:1.1.0@sha256:2b7ab5b97481d4670de29826b09999ec809ad94e1825cec39642023477742620

# The host name of the storage in the cluster, which the chart names
SKALI_BACKUP_STORAGE_HOST=skali-backup-storage

# The image of the Barman Cloud plugin's sidecar, which has barman's programs:
# `just db-restore` asks the storage with them what it holds. That of the plugin
# of SKALI_BARMAN_PLUGIN_CHART_VERSION
SKALI_BARMAN_IMAGE=ghcr.io/cloudnative-pg/plugin-barman-cloud-sidecar:v0.16.0@sha256:c669259e20ed1e11fad821f735c396c19d929985aa05b9544b13ecc8b5a386d0

# The local cluster: one per machine, shared by all variants and repos. What
# belongs to it is in the user's own data folder, outside every repo: its
# kubeconfig, and the certificate authority, which outlives the cluster.
# Another name, which only `just rehearsal-check --own-cluster` gives, is a
# cluster beside it, with a folder, a backup storage and a port of its own: all
# follow from the name, so that none of the shared one's is used with it.
SKALI_CLUSTER="${SKALI_CLUSTER:-skali}"
SKALI_CLUSTER_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/$SKALI_CLUSTER"
# the port of this machine where the cluster answers over HTTPS
if [[ "$SKALI_CLUSTER" == skali ]]; then
    SKALI_HTTPS_PORT=443
else
    SKALI_HTTPS_PORT="${SKALI_HTTPS_PORT:-8443}"
fi
SKALI_AUTHORITY_DIR="$SKALI_CLUSTER_DIR/authority"
# The storage's container and the volume with the backups, one per cluster
SKALI_BACKUP_STORAGE="$SKALI_CLUSTER-backup-storage"

# This machine's age key (ADR 0035 P9): where sops looks for it by default, or
# the file that SOPS_AGE_KEY_FILE names
SKALI_AGE_KEY_FILE="${SOPS_AGE_KEY_FILE:-${XDG_CONFIG_HOME:-$HOME/.config}/sops/age/keys.txt}"

require() { # require <tool>...
    local tool
    for tool in "$@"; do
        command -v "$tool" > /dev/null 2>&1 || die "$tool is not installed: run 'just setup'"
    done
}

has_version() { # has_version <version> <command...>: the command reports it
    local version="$1" out
    shift
    out="$("$@" 2> /dev/null)" && [[ "$out" == *"$version"* ]]
}

download() { # download <url> <file> <sha256>
    curl --proto '=https' --tlsv1.2 -fsSL -o "$2" "$1"
    echo "$3  $2" | sha256sum --check --quiet - || die "wrong checksum for $1"
}

# Prints "running", "stopped", or nothing when there is no cluster
cluster_state() {
    local list
    list="$(k3d cluster list -o json)" || die "k3d could not list the clusters: is Docker running?"
    jq -r --arg name "$SKALI_CLUSTER" \
        '.[] | select(.name == $name) | if .serversRunning > 0 then "running" else "stopped" end' <<< "$list"
}

# in_local_deployment <deployment>: sets the array `kube`, a kubectl for the
# namespace skali-<deployment> of the local cluster, and dies when the cluster
# or the deployment is not there. A deployment is named after its variant, or is
# another one such as demo-production.
in_local_deployment() {
    local deployment="$1" up="just cluster-up" state found others
    [[ -f "$REPO_DIR/variants/$deployment.json" ]] && up+=" $deployment"
    require k3d kubectl jq
    state="$(cluster_state)" || exit 1
    [[ -n "$state" ]] || die "there is no local cluster: run '$up'"
    [[ "$state" == running ]] || die "the local cluster is stopped: run '$up'"
    # the local cluster's kubeconfig only, never the user's current one
    export KUBECACHEDIR="$SKALI_CLUSTER_DIR/cache"
    kube=(kubectl --kubeconfig "$SKALI_CLUSTER_DIR/kubeconfig" -n "skali-$deployment")
    found="$("${kube[@]}" get namespace "skali-$deployment" --ignore-not-found -o name --request-timeout=10s)" ||
        die "the local cluster does not answer: run '$up'"
    [[ -z "$found" ]] || return 0
    others="$("${kube[@]}" get namespaces -o name | sed -n 's|^namespace/skali-||p' | tr '\n' ' ')"
    [[ -f "$REPO_DIR/variants/$deployment.json" ]] && die "there is no deployment $deployment in the local cluster: run '$up'"
    others="${others% }"
    die "there is no deployment $deployment in the local cluster (there: ${others:-none})"
}

# container_log <pod> <container> <restarts> [kubectl logs flags]: what the
# container wrote; the previous run's when it keeps restarting. Nothing when it
# has not started. Needs the array `kube`, a kubectl with cluster and namespace.
container_log() {
    local pod="$1" container="$2" restarts="$3" earlier
    shift 3
    # kubectl also succeeds when it only says that the earlier log is removed
    if [[ "${restarts:-0}" -gt 0 ]] &&
        earlier="$("${kube[@]}" logs "$pod" -c "$container" --previous "$@" 2> /dev/null)" &&
        [[ "$earlier" != "unable to retrieve container logs"* ]]; then
        printf '%s\n' "$earlier"
        return
    fi
    "${kube[@]}" logs "$pod" -c "$container" "$@" 2> /dev/null || true
}

# The values file of a variant's deployment; it need not exist. A project keeps
# them in deploy/ of its own repo; skali's, where deploy/ holds the chart, are
# in examples/.
values_file() {
    local folder=deploy
    [[ "$REPO_DIR" == "$SKALI_DIR" ]] && folder=examples
    echo "$REPO_DIR/$folder/$1/values.yaml"
}

# The values file a variant cannot be deployed without; prints it
require_values_file() { # require_values_file <variant>
    local file
    file="$(values_file "$1")"
    [[ -f "$file" ]] || die "$file is missing. The smallest one that works is this one line:

    address: skali-$1.localhost"
    echo "$file"
}

# Installs what the frontend packages of the repo need.
frontend_install() {
    "$SKALI_DIR/scripts/workspace.sh"
    pnpm --dir "$REPO_DIR" install --loglevel=warn --config.confirmModulesPurge=false >&2
}

# True when the folder has a file that git does not ignore, committed or not.
has_source() { # has_source <folder>
    local file
    while IFS= read -r -d '' file; do
        # a removed file stays listed until the removal is committed
        [[ -e "$1/$file" ]] && return 0
    done < <(git -C "$1" ls-files -z --cached --others --exclude-standard)
    return 1
}

# The frontend folders of the repo being worked on: its packages, and the
# pages of its tiles. A folder with only ignored files is skipped: git leaves
# those behind (node_modules/) when a tile is removed.
frontend_folders() {
    local folder by_git=false
    # Only git can tell. A repo that an outer one ignores as a whole is not
    # told apart from a leftover, so there every folder counts.
    if git -C "$REPO_DIR" rev-parse --is-inside-work-tree > /dev/null 2>&1 &&
        ! git -C "$REPO_DIR" check-ignore -q "$REPO_DIR"; then
        by_git=true
    fi
    for folder in "$REPO_DIR"/frontend/* "$REPO_DIR"/tiles/*/frontend; do
        [[ -d "$folder" ]] || continue
        if ! $by_git || has_source "$folder"; then
            echo "$folder"
        fi
    done
    return 0
}

# ESLint, Prettier and the type checker, and their configuration.
SKALI_LINT_DIR="$SKALI_DIR/frontend/lint"

# Runs the frontend's Prettier or ESLint with the shared configuration.
frontend_prettier() {
    "$SKALI_LINT_DIR/node_modules/.bin/prettier" --config "$SKALI_LINT_DIR/prettier.json" "$@"
}

frontend_eslint() {
    "$SKALI_LINT_DIR/node_modules/.bin/eslint" --config "$SKALI_LINT_DIR/eslint.config.js" \
        --max-warnings 0 "$@"
}

# True when the db-up container is running.
local_db_running() {
    command -v docker > /dev/null 2>&1 &&
        [[ -n "$(docker ps -q -f "name=^$SKALI_DB_CONTAINER\$" 2> /dev/null)" ]]
}

# The restart policy of the db-up container: it comes back after a restart of
# the machine, unless it was stopped
SKALI_DB_RESTART=unless-stopped

# True when the db-up container exists, running or not, with another policy.
local_db_lacks_restart_policy() {
    local policy
    policy="$(docker container inspect -f '{{.HostConfig.RestartPolicy.Name}}' "$SKALI_DB_CONTAINER" 2> /dev/null)" &&
        [[ "$policy" != "$SKALI_DB_RESTART" ]]
}

# Prints the database URL for tests: SKALI_DATABASE_URL, else the db-up
# database. Dies when neither is there.
database_url() {
    if [[ -n "${SKALI_DATABASE_URL:-}" ]]; then
        echo "$SKALI_DATABASE_URL"
    elif local_db_running; then
        echo "$SKALI_DB_LOCAL_URL"
    else
        die "no database for the tests: set SKALI_DATABASE_URL, or run 'just db-up' to start a local Postgres $SKALI_POSTGRES_MAJOR"
    fi
}

# Builds a generated program (variant-app.sh) into the checkout's target/, so
# that it shares the compiled dependencies with the workspace, and links it to
# target/variant/<variant>/<profile>/<program>, where the other recipes run it.
#
#   variant_cargo_build <app> <variant> <program> [cargo build flags]
variant_cargo_build() {
    local app="$1" variant="$2" program="$3" profile=debug
    shift 3
    [[ " $* " == *" --release "* ]] && profile=release
    local target="${CARGO_TARGET_DIR:-$REPO_DIR/target}"
    local out="$REPO_DIR/target/variant/$variant/$profile"
    cargo build --manifest-path "$app/Cargo.toml" --target-dir "$target" "$@"
    mkdir -p "$out"
    ln -f "$target/$profile/$program-$variant" "$out/$program" 2> /dev/null ||
        cp --remove-destination "$target/$profile/$program-$variant" "$out/$program"
}
