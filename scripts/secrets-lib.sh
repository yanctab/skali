# What the scripts that use a deployment's secrets share: secrets.sh and
# backup-storage.sh. Sourced after lib.sh, not run.

# The values file of a deployment; it need not exist. In skali's repo the
# rehearsal, demo-production, has its files in deploy/production.
deployment_values() {
    [[ "$1" =~ ^[a-z0-9][a-z0-9-]*$ ]] || die "name the deployment, such as demo-production"
    if [[ "$REPO_DIR" == "$SKALI_DIR" && "$1" == demo-production ]]; then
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

# require_key <sops file>: this machine has an age key
require_key() {
    [[ -f "$SKALI_AGE_KEY_FILE" ]] && return
    die "the age key is missing: $SKALI_AGE_KEY_FILE
Put your copy of it there, readable by you only, or make a first one with 'just secrets-key'"
}

# decrypt <sops file>: prints what it holds, to be piped on. Says which key is
# missing when this machine's is not one it is encrypted to.
decrypt() {
    local file="$1" mine recipients recipient
    require sops age-keygen
    require_key "$file"
    mine="$(age-keygen -y "$SKALI_AGE_KEY_FILE")" || die "$SKALI_AGE_KEY_FILE is not an age key"
    recipients="$(sed -n 's/^sops_age__list_[0-9]*__map_recipient=//p' "$file")"
    while IFS= read -r recipient; do
        if grep -qxF -- "$recipient" <<< "$mine"; then
            SOPS_AGE_KEY_FILE="$SKALI_AGE_KEY_FILE" sops decrypt "$file" || die "sops could not decrypt $file"
            return
        fi
    done <<< "$recipients"
    die "the age key for $file is missing: it is encrypted to ${recipients:0:24}...,
and $SKALI_AGE_KEY_FILE holds another key"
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
