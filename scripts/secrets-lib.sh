# What the scripts that use a deployment's secrets share: secrets.sh and
# backup-storage.sh. Sourced after lib.sh, not run.

# The sops file of a deployment, beside its values file; it need not exist. In
# skali's repo the rehearsal, demo-production, has its files in deploy/production.
secrets_file() {
    [[ "$1" =~ ^[a-z0-9][a-z0-9-]*$ ]] || die "name the deployment, such as demo-production"
    if [[ "$REPO_DIR" == "$SKALI_DIR" && "$1" == demo-production ]]; then
        echo "$REPO_DIR/deploy/production/secrets.enc.env"
    else
        echo "$(dirname "$(values_file "$1")")/secrets.enc.env"
    fi
}

# require_key <sops file>: this machine has an age key
require_key() {
    [[ -f "$SKALI_AGE_KEY_FILE" ]] && return
    die "the age key is missing: $SKALI_AGE_KEY_FILE
Put your copy of it there, readable by you only, or make a first one with 'just secrets-key'"
}
