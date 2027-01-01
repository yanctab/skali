#!/usr/bin/env bash
# Secrets in git, encrypted with sops and age (ADR 0035). They are decrypted on
# this machine only.
#
#   secrets.sh key                  make this machine's age key, once
#   secrets.sh edit <deployment>    open its secrets in an editor, and encrypt them again
#   secrets.sh apply <deployment>   put them into its namespace skali-<deployment> of the
#                                   local cluster, as Kubernetes Secrets
#   secrets.sh check <deployment>   check this machine's age key for it, without showing it
#   secrets.sh rekey <deployment> [--old-key <file>] [--production]
#                                   encrypt them anew, for the keys .sops.yaml names
#
# A deployment's secrets are the file secrets.enc.env beside its values file, in
# the repo the recipe is run in (REPO_DIR). .sops.yaml there names the public keys
# they are encrypted to.
#
# No secret may show in what a recipe prints, or among the arguments of a
# process: they go from one program to the next by pipe.
source "$(dirname "$0")/lib.sh"
source "$(dirname "$0")/secrets-lib.sh"

make_key() {
    local file="$SKALI_AGE_KEY_FILE" folder said
    require age-keygen git
    [[ ! -e "$file" ]] || die "$file is there already: it is left as it is"
    folder="$(dirname "$file")"
    while [[ ! -d "$folder" ]]; do
        folder="$(dirname "$folder")"
    done
    ! git -C "$folder" rev-parse --git-dir > /dev/null 2>&1 ||
        die "$file is inside a git repository: the key belongs outside every repo"
    umask 077
    mkdir -p "$(dirname "$file")"
    said="$(age-keygen -o "$file" 2>&1)" || die "age-keygen could not make the key: $said"
    echo "made an age key in $file, readable by you only"
    echo "its public key, which .sops.yaml names:"
    age-keygen -y "$file"
    echo "the key stays on this computer, in that file: the recipes read it from there"
    echo "the copy in your password manager is a backup: put one there now, and keep the file."
    echo "without the key the secrets cannot be read"
}

edit_secrets() {
    local file config="$REPO_DIR/.sops.yaml" private status=0
    require sops age-keygen
    file="$(secrets_file "$1")" || exit 1
    require_key
    # sops also finds keys of its own, and would open the editor with one of them
    [[ ! -f "$file" ]] || require_recipient "$file"
    [[ -f "$config" ]] || die "$config is missing: it names the public keys the secrets are encrypted to.
This line, with your public key from 'age-keygen -y $SKALI_AGE_KEY_FILE', is enough:

    creation_rules: [{path_regex: '\\.enc\\.env\$', age: age1...}]"
    [[ -d "$(dirname "$file")" ]] || die "there is no folder $(dirname "$file") for $1's secrets"

    # sops gives the editor a plain copy in a temporary folder, and leaves it there
    # when the terminal is closed or it is killed: the folder is one of our own, removed
    # on any end. A closing terminal may hang up twice: the removal, and rm with it,
    # ignores what would stop it half way
    private="$(umask 077 && mktemp -d "${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/skali-secrets.XXXXXX")"
    trap "trap '' INT TERM HUP; rm -rf '$private'" EXIT
    trap 'trap "" INT TERM HUP; exit 130' INT TERM HUP
    TMPDIR="$private" SOPS_AGE_KEY_FILE="$SKALI_AGE_KEY_FILE" sops --config "$config" edit "$file" || status=$?
    case "$status" in
        0) echo "saved $file, encrypted; commit it, then 'just secrets-apply $1'" ;;
        200) echo "nothing was changed" ;; # sops's own status for that
        *) die "$file is unchanged: sops or the editor failed" ;;
    esac
}

# require_private_key: the age key is there, and its user's only
require_private_key() {
    find_key
    ! others_can_read || die "others can read $SKALI_AGE_KEY_FILE, the age key.
Make it readable by you only: chmod 600 '$SKALI_AGE_KEY_FILE'"
}

check_key() {
    local file
    require age-keygen
    file="$(secrets_file "$1")" || exit 1
    require_private_key
    [[ -f "$file" ]] || die "$file is missing: $1 has no secrets; 'just secrets-edit $1' makes them"
    require_recipient "$file"
    echo "the age key in $SKALI_AGE_KEY_FILE is fine: $1's secrets are encrypted to it,
and only you can read it"
}

rekey_secrets() {
    local deployment="" old="" production="" file private config="$REPO_DIR/.sops.yaml"
    local usage="usage: just secrets-rekey <deployment> [--old-key <file>] [--production]"
    while (($#)); do
        case "$1" in
            --old-key)
                (($# > 1)) || die "$usage"
                old="$2"
                [[ "$old" == /* ]] || old="$INVOCATION_DIR/$old"
                shift
                ;;
            --production) production=1 ;;
            -*) die "$usage" ;;
            *)
                [[ -z "$deployment" ]] || die "$usage"
                deployment="$1"
                ;;
        esac
        shift
    done
    [[ -n "$deployment" ]] || die "$usage"
    require sops age-keygen
    file="$(secrets_file "$deployment")" || exit 1
    # demo-production stays guarded when another deployment is named production
    [[ "$deployment" != demo-production && "$deployment" != "$SKALI_PRODUCTION_DEPLOYMENT" || -n "$production" ]] ||
        die "$deployment is the rehearsal of production: its secrets are rekeyed only with --production as well"

    require_private_key
    # not find_key's refusal: a new key could not read what the old one locked
    [[ -z "$old" || -f "$old" ]] || die "there is no file $old, given with --old-key.
Give the path of the old key file"
    [[ -z "$old" ]] || (SKALI_AGE_KEY_FILE="$old" && require_private_key)
    [[ -f "$file" ]] || die "$file is missing: $deployment has no secrets; 'just secrets-edit $deployment' makes them"
    # the key that reads the file as it is now
    if [[ -n "$old" ]]; then
        (SKALI_AGE_KEY_FILE="$old" &&
            require_recipient "$file" "" "the old key given with --old-key cannot read the secrets in $file")
    else
        require_recipient "$file" "After a changed key, give the old one with --old-key <file>"
    fi

    # sops changes the file in place: it is put back unless all of this succeeds
    private="$(mktemp -d "${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/skali-secrets.XXXXXX")"
    cp "$file" "$private/before"
    trap "cp '$private/before' '$file'; rm -rf '$private'" EXIT
    trap 'exit 130' INT TERM HUP
    # the old key reads the file until it is encrypted to the new one
    local -x SOPS_AGE_KEY_FILE="$SKALI_AGE_KEY_FILE" SOPS_AGE_KEY=""
    [[ -z "$old" ]] || SOPS_AGE_KEY="$(cat "$old")"
    sops --config "$config" updatekeys --yes "$file" > /dev/null 2>&1 || die "sops could not rekey $file"
    require_current_key_reads "$file" "$private"
    sops rotate --in-place "$file" || die "sops could not rekey $file"
    require_current_key_reads "$file" "$private"
    trap "rm -rf '$private'" EXIT
    echo "rekeyed $file
$file decrypts with the key in $SKALI_AGE_KEY_FILE; commit it"
}

# require_current_key_reads <sops file> <empty folder>: it decrypts with this
# machine's key and no other. sops also reads the key file of the config folder
# and the keys in its environment, which are hidden from it here.
require_current_key_reads() {
    env -u SOPS_AGE_KEY_CMD SOPS_AGE_KEY="" SOPS_AGE_KEY_FILE="$SKALI_AGE_KEY_FILE" \
        XDG_CONFIG_HOME="$2" sops decrypt "$1" > /dev/null 2>&1 ||
        die "$1 does not decrypt with the key in $SKALI_AGE_KEY_FILE once it is encrypted to the keys
in $REPO_DIR/.sops.yaml: put that key's public key there (age-keygen -y prints it).
The file is left as it was"
}

apply_secrets() {
    local deployment="$1" namespace="skali-$1" manifest state found
    require jq k3d kubectl
    read_storage_access "$deployment"
    manifest="$(storage_access | jq --arg namespace "$namespace" '{
        apiVersion: "v1", kind: "Secret", type: "Opaque",
        metadata: {name: "backup-storage", namespace: $namespace},
        data: map_values(@base64)}')"

    state="$(cluster_state)" || exit 1
    [[ "$state" == running ]] || die "there is no local cluster that runs: run 'just cluster-up' first"
    # the local cluster's kubeconfig only, never the user's current one
    export KUBECACHEDIR="$SKALI_CLUSTER_DIR/cache"
    local kube=(kubectl --kubeconfig "$SKALI_CLUSTER_DIR/kubeconfig" --request-timeout=30s)
    found="$("${kube[@]}" get namespace "$namespace" --ignore-not-found -o name)" ||
        die "the local cluster does not answer: run 'just cluster-up'"
    [[ -n "$found" ]] || "${kube[@]}" create namespace "$namespace"
    # applied on the server, which keeps no copy of the secret in an annotation
    printf '%s\n' "$manifest" |
        "${kube[@]}" apply --server-side --field-manager=skali-secrets --force-conflicts -f -
}

case "${1:-}" in
    key) make_key ;;
    edit) edit_secrets "${2:-}" ;;
    apply) apply_secrets "${2:-}" ;;
    check) check_key "${2:-}" ;;
    rekey) rekey_secrets "${@:2}" ;;
    *) die "usage: secrets.sh key | edit <deployment> | apply <deployment> | check <deployment> | rekey <deployment>" ;;
esac
