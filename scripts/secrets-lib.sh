# What the scripts that use a deployment's secrets share: secrets.sh and
# backup-storage.sh. Sourced after lib.sh, not run.

# The values file of a deployment; it need not exist. In skali's repo production,
# which is rehearsed as demo-production, has its files in deploy/production.
deployment_values() {
    [[ "$1" =~ ^[a-z0-9][a-z0-9-]*$ ]] || die "name the deployment, such as demo-production"
    if [[ "$REPO_DIR" == "$SKALI_DIR" && "$1" == "$SKALI_PRODUCTION_DEPLOYMENT" ]]; then
        echo "$REPO_DIR/deploy/production/values.yaml"
    else
        values_file "$1"
    fi
}

# The sops file of a deployment, beside its values file; it need not exist
secrets_file() {
    local values
    values="$(deployment_values "$1")" || exit 1
    echo "$(dirname "$values")/secrets.enc.env"
}

# others_can_read: the key file is not its user's only
others_can_read() {
    (( 8#$(stat -Lc %a "$SKALI_AGE_KEY_FILE") & 8#044 ))
}

# find_key: this machine has an age key
find_key() {
    [[ -f "$SKALI_AGE_KEY_FILE" ]] && return
    die "the age key is missing: $SKALI_AGE_KEY_FILE
Put your copy of it there, readable by you only, or make a first one with 'just secrets-key'"
}

# require_key: as find_key, and warns when others can read it
require_key() {
    find_key
    ! others_can_read || echo "warning: others can read $SKALI_AGE_KEY_FILE, the age key.
Make it readable by you only: chmod 600 '$SKALI_AGE_KEY_FILE'" >&2
}

# require_recipient <sops file> [<hint>] [<refusal>]: this machine's age key is one that
# the file is encrypted to; when it is not, the refusal begins what is said, which
# the hint ends
require_recipient() {
    local file="$1" hint="${2:-}" refusal="${3:-}" mine recipients recipient
    # what age-keygen says of a file it cannot read may quote it: not shown
    mine="$(age-keygen -y "$SKALI_AGE_KEY_FILE" 2> /dev/null)" || die "$SKALI_AGE_KEY_FILE is not an age key
Put your copy of the key there, as your password manager has it, readable by you only"
    recipients="$(sed -n 's/^sops_age__list_[0-9]*__map_recipient=//p' "$file")"
    while IFS= read -r recipient; do
        ! grep -qxF -- "$recipient" <<< "$mine" || return 0
    done <<< "$recipients"
    die "${refusal:-the age key for $file is missing}: it is encrypted to ${recipients:0:24}...,
and $SKALI_AGE_KEY_FILE holds another key.
Put your copy of the right key there, as your password manager has it, readable by you only${hint:+
$hint}"
}

# decrypt <sops file>: prints what it holds, to be piped on. Says which key is
# missing when this machine's is not one it is encrypted to.
decrypt() {
    require sops age-keygen
    require_key
    require_recipient "$1"
    SOPS_AGE_KEY_FILE="$SKALI_AGE_KEY_FILE" sops decrypt "$1" || die "sops could not decrypt $1"
}

# read_storage_access <deployment>: decrypts its secrets, and sets `access` to
# the access to the backup storage, checked to be all the file holds
read_storage_access() {
    local file plain wrong
    file="$(secrets_file "$1")" || exit 1
    [[ -f "$file" ]] || die "$file is missing: $1 has no secrets; 'just secrets-edit $1' makes them"
    plain="$(decrypt "$file")" || exit 1
    access="$(printf '%s\n' "$plain" | jq -Rn '[inputs
        | select(test("^\\s*(#|$)") | not) | capture("^(?<key>[^=]*)=(?<value>.*)$")] | from_entries')"
    # the names only: a value must not show
    wrong="$(printf '%s\n' "$access" | jq -r '
        ["BACKUP_STORAGE_ACCESS_KEY_ID", "BACKUP_STORAGE_SECRET_ACCESS_KEY"] as $names
        | [(keys - $names)[] | "it does not know \(.)"]
        + [($names - [to_entries[] | select(.value != "") | .key])[] | "it lacks \(.)"] | join(", ")')"
    [[ -z "$wrong" ]] || die "$file: $wrong"
}

# storage_access: the access as the storage's clients name it, as JSON
storage_access() {
    printf '%s\n' "$access" |
        jq '{ACCESS_KEY_ID: .BACKUP_STORAGE_ACCESS_KEY_ID, ACCESS_SECRET_KEY: .BACKUP_STORAGE_SECRET_ACCESS_KEY}'
}
