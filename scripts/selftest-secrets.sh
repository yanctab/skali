#!/usr/bin/env bash
# Tests the recipes of secrets and backup storage (ADR 0035): just secrets-key,
# secrets-edit, secrets-apply and backup-storage-*, in a club's variant repo and
# with age keys made for the test. sops and age are real; docker, k3d, kubectl
# and curl are stand-ins (system boundaries), so no cluster is needed. The
# developer's own key is out of reach: HOME is a temporary folder.
# Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR SOPS_AGE_KEY SOPS_AGE_KEY_CMD SOPS_AGE_KEY_FILE XDG_CONFIG_HOME XDG_DATA_HOME
export PATH="$HOME/.local/bin:$PATH"
export HOME="$tmp/home"
mkdir -p "$HOME"
failed=0

check() { # check <name> <command...>
    local name="$1"
    shift
    if "$@" > "$tmp/output" 2>&1; then
        echo "ok   selftest: $name"
    else
        echo "FAIL selftest: $name"
        sed 's/^/     /' "$tmp/output"
        failed=$((failed + 1))
    fi
}

# refuses <name> <expected message> <command...>: the command must fail and say why
refuses() {
    local name="$1" message="$2" status=0
    shift 2
    "$@" > "$tmp/output" 2>&1 || status=$?
    cp "$tmp/output" "$tmp/refusal" # for a check of what else it says
    if [[ $status == 0 ]]; then
        echo "FAIL selftest: $name (the command succeeded)"
        failed=$((failed + 1))
    elif grep -qF -- "$message" "$tmp/output"; then
        echo "ok   selftest: $name"
    else
        echo "FAIL selftest: $name (no message containing '$message')"
        sed 's/^/     /' "$tmp/output"
        failed=$((failed + 1))
    fi
}

# just setup: a download that is not the released file is refused. The other
# tools of the script report their version already, and curl serves anything
mkdir -p "$tmp/fake-home/.local/bin" "$tmp/fake-download"
(
    source "$skali/scripts/lib.sh"
    for tool in "k3d $SKALI_K3D_VERSION" "kubectl $SKALI_KUBECTL_VERSION" "helm $SKALI_HELM_VERSION"; do
        printf '#!/usr/bin/env bash\necho %s\n' "${tool#* }" > "$tmp/fake-home/.local/bin/${tool% *}"
    done
)
cat > "$tmp/fake-download/curl" << 'STUB'
#!/usr/bin/env bash
while [[ $# -gt 0 ]]; do
    [[ "$1" != -o ]] || { echo "not the released file" > "$2"; exit 0; }
    shift
done
STUB
chmod +x "$tmp"/fake-home/.local/bin/* "$tmp/fake-download/curl"
tools() { env HOME="$tmp/fake-home" PATH="$tmp/fake-download:$PATH" "$skali/scripts/cluster-tools.sh"; }
refuses "setup installs sops only as its release has it" \
    "wrong checksum for https://github.com/getsops/sops/releases/download/v3.13.3/sops-v3.13.3.linux." tools
printf '#!/usr/bin/env bash\necho sops 3.13.3\n' > "$tmp/fake-home/.local/bin/sops"
chmod +x "$tmp/fake-home/.local/bin/sops"
refuses "setup installs age only as its release has it" \
    "wrong checksum for https://github.com/FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-linux-" tools

# A club's repo: a justfile that imports skali.just, with skali in skali/
repo="$tmp/repo"
mkdir -p "$repo/skali" "$repo/variants"
cp -r "$skali/skali.just" "$skali/scripts" "$repo/skali/"
printf "import 'skali/skali.just'\n" > "$repo/justfile"
printf '{"tiles": []}\n' > "$repo/variants/club.json"
cd "$repo"

# just secrets-key
key="$HOME/.config/sops/age/keys.txt"
makes_the_key() {
    just secrets-key > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ "$(stat -c %a "$key")" == 600 && "$(stat -c %a "$(dirname "$key")")" == 700 ]] || { stat -c '%a %n' "$key"; return 1; }
    # it says where the key is and which public key is its own, never the key
    grep -qF "$key" "$tmp/said" && grep -qF "$(age-keygen -y "$key")" "$tmp/said" &&
        ! grep -q AGE-SECRET-KEY "$tmp/said"
}
check "secrets-key makes a key that only its user can read, outside the repo" makes_the_key
says_where_it_lives() {
    grep -qF "the key stays on this computer" "$tmp/said" &&
        grep -qF "the copy in your password manager is a backup" "$tmp/said"
}
check "secrets-key says that the key stays on the computer, and the copy is a backup" says_where_it_lives
keeps_the_key() {
    local before
    before="$(sha256sum "$key")"
    ! just secrets-key > "$tmp/said" 2>&1 && grep -qF "is there already" "$tmp/said" &&
        [[ "$(sha256sum "$key")" == "$before" ]]
}
check "secrets-key never overwrites a key" keeps_the_key
takes_the_named_file() {
    SOPS_AGE_KEY_FILE="$tmp/named/key" just secrets-key > /dev/null && [[ -f "$tmp/named/key" ]]
}
check "secrets-key makes the file that SOPS_AGE_KEY_FILE names" takes_the_named_file
git init -q "$tmp/some-repo"
refuses "a key inside a repo is refused" "inside a git repository" \
    env SOPS_AGE_KEY_FILE="$tmp/some-repo/not/yet/key" just secrets-key

# just secrets-edit, in the club's repo and with its own key
mkdir -p deploy/club
printf 'address: skali-club.localhost\n' > deploy/club/values.yaml
secrets=deploy/club/secrets.enc.env
refuses "secrets-edit in a repo without .sops.yaml says that it is needed" ".sops.yaml" just secrets-edit club
printf 'creation_rules:\n  - path_regex: \\.enc\\.env$\n    age: %s\n' "$(age-keygen -y "$key")" > .sops.yaml

# An editor that writes what $CONTENT holds, and notes which file it was given
cat > "$tmp/editor" << 'STUB'
#!/usr/bin/env bash
echo "$1" > "$EDITED"
cp "$1" "$SEEN"
[[ -z "${CONTENT:-}" ]] || printf '%s\n' "$CONTENT" > "$1"
[[ -z "${STOP:-}" ]] || eval "$STOP"
STUB
chmod +x "$tmp/editor"
export SOPS_EDITOR="$tmp/editor" EDITED="$tmp/edited" SEEN="$tmp/seen"
access=$'BACKUP_STORAGE_ACCESS_KEY_ID=club-backups\nBACKUP_STORAGE_SECRET_ACCESS_KEY=not-a-real-secret-4711'

decrypted() { SOPS_AGE_KEY_FILE="$key" sops decrypt "$secrets"; }
left_behind() { # the plain file the editor was given, or its folder, is still there
    [[ -e "$(cat "$EDITED")" || -e "$(dirname "$(cat "$EDITED")")" ]]
}
saves_encrypted() {
    CONTENT="$access" just secrets-edit club && [[ "$(decrypted)" == "$access" ]] &&
        grep -q 'ENC\[' "$secrets" && ! grep -q 'not-a-real-secret\|club-backups' "$secrets" && ! left_behind
}
check "secrets-edit saves a new file encrypted, and leaves no plain copy" saves_encrypted
opens_decrypted() {
    CONTENT="" just secrets-edit club && [[ "$(cat "$SEEN")" == "$access" ]] && ! left_behind
}
check "secrets-edit opens the decrypted content, also when nothing is changed" opens_decrypted
stopped() { # stopped <how the editor stops>: in a process group of its own
    local before status=0 plain wrong=0
    before="$(sha256sum "$secrets")"
    rm -f "$EDITED"
    # The shell between just and the script dies at once on a hangup, so just ends
    # while the script still removes the plain copy. Every process of the run holds
    # the pipe: cat, outside their group, ends when the last of them has ended.
    PATH="${run_path:-$PATH}" STOP="$1" CONTENT=HALF=written setsid --wait just secrets-edit club 2>&1 | cat || status=$?
    [[ $status != 0 ]] || { echo "exit code 0: secrets-edit ended with success"; wrong=1; }
    if [[ ! -s "$EDITED" ]]; then
        echo "no file was given to the editor (exit code $status)"
        wrong=1
    elif left_behind; then
        plain="$(cat "$EDITED")"
        [[ -e "$plain" ]] || plain="$(dirname "$plain")"
        echo "left behind: $plain (exit code $status)"
        wrong=1
    fi
    [[ "$(sha256sum "$secrets")" == "$before" ]] || { echo "the encrypted file changed (exit code $status)"; wrong=1; }
    return "$wrong"
}
check "no plain copy is left when the editor is interrupted" stopped 'kill -INT 0'
check "no plain copy is left when sops is stopped" stopped 'kill -TERM $PPID; sleep 0.2'
check "no plain copy is left when the editor fails" stopped 'exit 1'
# sops removes its plain copy itself on an interrupt, not on these
check "no plain copy is left when the terminal is closed" stopped 'kill -HUP 0'
check "no plain copy is left when sops is killed" stopped 'kill -KILL $PPID; sleep 0.2'
# A closing terminal may hang up more than once: here again as rm starts on the copy
mkdir -p "$tmp/hanging-up"
printf '#!/usr/bin/env bash\nkill -HUP 0\nexec %s "$@"\n' "$(command -v rm)" > "$tmp/hanging-up/rm"
chmod +x "$tmp/hanging-up/rm"
hung_up_twice() { run_path="$tmp/hanging-up:$PATH" stopped 'kill -HUP 0'; }
check "no plain copy is left when the terminal hangs up again during the removal" hung_up_twice

# just secrets-apply, among stand-ins for the cluster's tools. Every argument of
# the programs that see the secrets is noted, as the process list shows it
export STATE="$tmp/state"
mkdir -p "$STATE" "$tmp/bin"
cat > "$tmp/bin/k3d" << 'STUB'
#!/usr/bin/env bash
if [[ -e "$STATE/no-cluster" ]]; then echo '[]'; else echo '[{"name":"skali","serversRunning":1}]'; fi
STUB
cat > "$tmp/bin/kubectl" << 'STUB'
#!/usr/bin/env bash
all="$*"
echo "kubectl $all" >> "$STATE/calls"
case "$all" in
    *"get namespace "*) name="${all#*get namespace }" && name="${name%% *}"
        [[ ! -e "$STATE/namespace-$name" ]] || echo "namespace/$name" ;;
    *"create namespace "*) name="${all##*create namespace }" && touch "$STATE/namespace-${name%% *}" ;;
    *" apply "*) cat > "$STATE/applied" && echo "secret/backup-storage serverside-applied" ;;
esac
STUB
# the real programs, their arguments noted on the way
for program in jq sops base64 age-keygen; do
    printf '#!/usr/bin/env bash\necho "%s $*" >> "$STATE/calls"\nexec %s "$@"\n' \
        "$program" "$(command -v "$program")" > "$tmp/bin/$program"
done
chmod +x "$tmp"/bin/*
apply() { env PATH="$tmp/bin:$PATH" just secrets-apply "$@"; }
applied() { # applied <jq filter>: what kubectl was given
    jq -r "$1" "$STATE/applied"
}
# nothing that changes the cluster was run
untouched() { [[ ! -e "$STATE/applied" ]] && ! grep -q '^kubectl .*\(create\|apply\|delete\|patch\)' "$STATE/calls"; }
reset_cluster() { rm -rf "$STATE" && mkdir -p "$STATE" && : > "$STATE/calls"; }

reset_cluster
applies() {
    apply club > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ -e "$STATE/namespace-skali-club" ]] &&
        [[ "$(applied '[.kind, .metadata.namespace, .metadata.name] | join(" ")')" == "Secret skali-club backup-storage" ]] &&
        [[ "$(applied '.data.ACCESS_KEY_ID | @base64d')" == club-backups ]] &&
        [[ "$(applied '.data.ACCESS_SECRET_KEY | @base64d')" == not-a-real-secret-4711 ]]
}
check "secrets-apply makes the namespace and puts the secret into it" applies
again() {
    apply club && [[ "$(grep -c '^kubectl .* create namespace' "$STATE/calls")" == 1 ]]
}
check "secrets-apply is safe to run again" again
shows_nothing() {
    local secret
    for secret in not-a-real-secret-4711 "$(printf not-a-real-secret-4711 | command base64)" AGE-SECRET-KEY; do
        ! grep -qF -- "$secret" "$STATE/calls" "$tmp/said" || { echo "$secret shows"; return 1; }
    done
}
check "secrets-apply shows the secret neither in its output nor among any arguments" shows_nothing
# Argo CD removes and shows only what it has marked as its own, or what that owns
not_argocds() {
    [[ "$(applied '.metadata | [.labels, .annotations, .ownerReferences] | map(select(. != null)) | length')" == 0 ]] &&
        ! grep -q 'kind: Secret' "$skali"/deploy/cluster/argocd/*.yaml
}
check "the secret is not one that Argo CD manages" not_argocds

reset_cluster
refuses "secrets-apply without a file names it" "$repo/deploy/demo-production/secrets.enc.env" apply demo-production
check "and changes nothing: skali's own file is never read from a variant repo" untouched
reset_cluster
mv "$key" "$key.away"
refuses "secrets-apply without the age key says which file is missing" "the age key is missing: $key" apply club
check "without the key it changes nothing" untouched
reset_cluster
age-keygen -o "$key" 2> /dev/null
refuses "secrets-apply with another key says which key is missing" \
    "encrypted to $(command age-keygen -y "$key.away" | cut -c1-24)" apply club
check "with another key it changes nothing" untouched
mv "$key.away" "$key"
reset_cluster
cp "$secrets" "$tmp/kept"
CONTENT="$access"$'\nMISPELLED=not-a-real-secret-4711' just secrets-edit club > /dev/null
refuses "secrets-apply refuses a name it does not know" "MISPELLED" apply club
check "and changes nothing then" untouched
CONTENT="BACKUP_STORAGE_ACCESS_KEY_ID=club-backups" just secrets-edit club > /dev/null
refuses "secrets-apply refuses a file that lacks a value" "BACKUP_STORAGE_SECRET_ACCESS_KEY" apply club
cp "$tmp/kept" "$secrets"
reset_cluster
touch "$STATE/no-cluster"
refuses "secrets-apply without a cluster says so" "there is no local cluster" apply club

# just secrets-check: the key is looked at, never shown
chmod 600 "$key"
checks() { env PATH="$tmp/bin:$PATH" just secrets-check "$@"; }
no_key_shows() { ! grep -q AGE-SECRET-KEY "$tmp/refusal" "$tmp/said" "$STATE/calls"; }

reset_cluster
passes() {
    checks club > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    grep -qF "$key" "$tmp/said" && no_key_shows
}
check "secrets-check passes a key that is there, fits and is its user's only" passes
refuses "secrets-check without a key says where it is to be" "the age key is missing: $key" \
    env SOPS_AGE_KEY_FILE="$key" bash -c 'mv "$0" "$0.away"; just secrets-check club; s=$?; mv "$0.away" "$0"; exit $s' "$key"
check "and how to get it back" grep -qF "Put your copy of it there" "$tmp/refusal"
mv "$key" "$key.away"
command age-keygen -o "$key" 2> /dev/null
refuses "secrets-check with another key says that the secrets are not encrypted to it" "holds another key" checks club
check "and how to fix it" grep -qF "Put your copy of the right key there" "$tmp/refusal"
check "without naming --old-key, which secrets-check does not take" \
    bash -c '! grep -qF -- --old-key "$0"' "$tmp/refusal"
check "without showing a key" no_key_shows
printf 'AGE-SECRET-KEY-1NOTAKEY\n' > "$key"
refuses "secrets-check with a broken key file says so" "$key is not an age key" checks club
check "and how to fix it, without showing what is in it" \
    bash -c 'grep -qF "Put your copy" "$0" && ! grep -q AGE-SECRET-KEY "$0"' "$tmp/refusal"
mv "$key.away" "$key"
for mode in 640 604; do
    chmod "$mode" "$key"
    refuses "secrets-check refuses a key with mode $mode, and says how to fix it" "chmod 600 '$key'" checks club
    check "and says that others can read it, without showing it" \
        bash -c 'grep -qF "others can read" "$0" && ! grep -q AGE-SECRET-KEY "$0"' "$tmp/refusal"
done
chmod 400 "$key"
check "secrets-check passes a key that its user can only read" checks club
chmod 600 "$key"
refuses "secrets-check of a deployment without secrets names the file" \
    "$repo/deploy/demo-production/secrets.enc.env is missing" checks demo-production

# just secrets-edit with a key the file is not encrypted to: sops would find the
# default key by itself and open the editor all the same
mkdir -p "$tmp/other"
command age-keygen -o "$tmp/other/key" 2> /dev/null
reset_cluster
rm -f "$EDITED"
refuses "secrets-edit with a key that is not a recipient says which key the file wants" \
    "encrypted to $(command age-keygen -y "$key" | cut -c1-24)" \
    env PATH="$tmp/bin:$PATH" CONTENT="" SOPS_AGE_KEY_FILE="$tmp/other/key" just secrets-edit club
check "and which key file holds another one, and what to do" \
    bash -c 'grep -qF "$0 holds another key" "$1" && grep -qF "Put your copy of the right key there" "$1"' \
    "$tmp/other/key" "$tmp/refusal"
check "and starts neither sops nor the editor" bash -c '! grep -q "^sops " "$0" && [[ ! -e "$1" ]]' "$STATE/calls" "$EDITED"

# In skali's own repo the rehearsal's secrets are in deploy/production
own="$tmp/own"
mkdir -p "$own/deploy/production"
cp -r "$skali/skali.just" "$skali/scripts" "$own/"
printf "import 'skali.just'\n" > "$own/justfile"
cp .sops.yaml "$own/"
cp "$secrets" "$own/deploy/production/secrets.enc.env"
reset_cluster
applies_the_rehearsals() {
    env -C "$own" PATH="$tmp/bin:$PATH" just secrets-apply demo-production &&
        [[ "$(applied .metadata.namespace)" == skali-demo-production ]]
}
check "in skali the rehearsal's secrets come from deploy/production" applies_the_rehearsals
applies_the_named_ones() {
    env -C "$own" PATH="$tmp/bin:$PATH" SKALI_PRODUCTION_DEPLOYMENT=e2e-101 just secrets-apply e2e-101 &&
        [[ "$(applied .metadata.namespace)" == skali-e2e-101 ]]
}
check "SKALI_PRODUCTION_DEPLOYMENT names another deployment with its files in deploy/production" applies_the_named_ones

# just backup-storage-*: docker is a stand-in, which notes its arguments and what
# it gets in its environment
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
echo "docker $*" >> "$STATE/calls"
case "$1 $2" in
    "network inspect") [[ ! -e "$STATE/no-network" ]] ;;
    "ps -aq") [[ ! -e "$STATE/container" ]] || echo 0123abc ;;
    "run -d") env | grep '^RUSTFS' | sort > "$STATE/env"; touch "$STATE/container" "$STATE/volume" ;;
    "rm -f") rm -f "$STATE/container" ;;
    "volume rm") rm -f "$STATE/volume" ;;
    "volume ls") [[ ! -e "$STATE/volume" ]] || echo skali-backup-storage ;;
esac
STUB
chmod +x "$tmp/bin/docker"
storage() { env PATH="$tmp/bin:$PATH" just "backup-storage-$1" "${@:2}"; }
starts_with() { grep -E '^docker run ' "$STATE/calls" | tail -n 1; }

reset_cluster
starts() {
    storage up club > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ "$(cat "$STATE/env")" == *"RUSTFS_ACCESS_KEY=club-backups"* ]] &&
        [[ "$(cat "$STATE/env")" == *"RUSTFS_SECRET_KEY=not-a-real-secret-4711"* ]] &&
        [[ "$(starts_with)" == *"-v skali-backup-storage:/data"*"rustfs/rustfs:1.1.0@sha256:"* ]]
}
check "backup-storage-up starts the pinned S3 server with the access of the secrets" starts
starts_again_after_a_reboot() { [[ "$(starts_with)" == *"--restart unless-stopped "* ]]; }
check "the storage starts again after a restart of the machine, unless it was stopped" starts_again_after_a_reboot
unreachable_from_outside() {
    [[ "$(starts_with)" == *"--network k3d-skali "* ]] &&
        ! grep -E '^docker run .* (-p|-P|--publish|--publish-all|--network[ =]host|--net[ =]host)([ =]|$)' "$STATE/calls"
}
check "the storage is on the cluster's network only, with no port on this machine" unreachable_from_outside
storage_shows_nothing() { ! grep -qF not-a-real-secret-4711 "$STATE/calls" "$tmp/said"; }
check "backup-storage-up shows the secret neither in its output nor among any arguments" storage_shows_nothing
keeps_the_data() {
    storage up club && storage down && [[ -e "$STATE/volume" && ! -e "$STATE/container" ]] &&
        ! grep -q '^docker volume rm' "$STATE/calls"
}
check "starting again and stopping the storage keep its data" keeps_the_data
deletes_the_data() { storage up club && storage delete && [[ ! -e "$STATE/volume" && ! -e "$STATE/container" ]]; }
check "backup-storage-delete deletes it" deletes_the_data
# the storage of a cluster of its own: the same name in that cluster, and
# nothing of the shared one is named
reset_cluster
own_storage() {
    SKALI_CLUSTER=skali-rehearsal storage up club > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ "$(starts_with)" == *"--name skali-rehearsal-backup-storage "* &&
        "$(starts_with)" == *"--network k3d-skali-rehearsal --network-alias skali-backup-storage "* &&
        "$(starts_with)" == *"-v skali-rehearsal-backup-storage:/data "* ]] &&
        SKALI_CLUSTER=skali-rehearsal storage delete > "$tmp/said" 2>&1 &&
        ! grep -qE '(--name|-f|rm) skali-backup-storage( |$)' "$STATE/calls" || { cat "$STATE/calls"; return 1; }
}
check "the storage of a cluster of its own has a name of its own, and its usual name in that cluster" own_storage
# the only command in skali that removes that volume
only_delete_removes_it() {
    # by file name: the folder skali is in may itself be named after the selftest
    [[ "$(cd "$skali/scripts" && grep -l 'volume rm\|volume prune\|system prune' -- *.sh | grep -v '^selftest')" == backup-storage.sh ]]
}
check "no other script removes a volume" only_delete_removes_it
reset_cluster
touch "$STATE/no-network"
refuses "backup-storage-up without the cluster's network says so" "run 'just cluster-up' first" storage up club
check "and starts nothing" bash -c '! grep -q "^docker run" "$STATE/calls"'
reset_cluster
mv "$key" "$key.away"
refuses "backup-storage-up without the age key says so" "the age key is missing: $key" storage up club
check "and leaves a running storage alone" bash -c '! grep -q "^docker \(run\|rm\)" "$STATE/calls"'
mv "$key.away" "$key"

# a key that others can read: the recipes that use it warn, and go on
warning="warning: others can read $key"
warns() { # warns <command...>: it succeeds, warns and shows no key
    "$@" > "$tmp/said" 2>&1 && grep -qF "$warning" "$tmp/said" && grep -qF "chmod 600 '$key'" "$tmp/said" &&
        ! grep -q AGE-SECRET-KEY "$tmp/said" || { cat "$tmp/said"; return 1; }
}
quiet() { "$@" > "$tmp/said" 2>&1 && ! grep -qF "others can read" "$tmp/said" || { cat "$tmp/said"; return 1; }; }
for command in "just secrets-edit" apply "storage up"; do
    reset_cluster
    chmod 640 "$key"
    CONTENT="" check "$command warns when others can read the key" warns $command club
    chmod 600 "$key"
    CONTENT="" check "$command does not warn when only its user can" quiet $command club
done

# just secrets-rekey, after a changed key: the old one is set aside, a new one
# made, and .sops.yaml names the new one
old="$(dirname "$key")/old.txt"
public_keys() { printf 'creation_rules:\n  - path_regex: \\.enc\\.env$\n    age: %s\n' "$(command age-keygen -y "$1")"; }
mv "$key" "$old"
command age-keygen -o "$key" 2> /dev/null
cp "$secrets" "$tmp/before"
public_keys "$key" > .sops.yaml
# with that key only: sops reads the key file of the config folder as well
plain() { XDG_CONFIG_HOME="$tmp/no-keys" SOPS_AGE_KEY_FILE="$1" sops decrypt "${2:-$secrets}"; }
rekeys() {
    env PATH="$tmp/bin:$PATH" just secrets-rekey club --old-key "$old" > "$tmp/said" 2>&1 || { cat "$tmp/said"; return 1; }
    [[ "$(plain "$key")" == "$access" ]] && ! plain "$old" > /dev/null 2>&1 &&
        # a new data key too: every value is encrypted anew
        [[ "$(grep ^BACKUP_STORAGE_ACCESS "$secrets")" != "$(grep ^BACKUP_STORAGE_ACCESS "$tmp/before")" ]]
}
refuses "secrets-rekey without the old key, after a changed key, names --old-key" \
    "After a changed key, give the old one with --old-key <file>" just secrets-rekey club
wrong="$tmp/other/key"
refuses "secrets-rekey with a wrong --old-key says that the given key cannot read the secrets" \
    "the old key given with --old-key cannot read the secrets in $repo/$secrets" \
    just secrets-rekey club --old-key "$wrong"
check "without the --old-key hint" bash -c '! grep -qF "After a changed key" "$0"' "$tmp/refusal"
check "and changes nothing" cmp "$tmp/before" "$secrets"
gone="$tmp/no-such-key"
refuses "secrets-rekey with an --old-key that does not exist names --old-key and the path" \
    "there is no file $gone, given with --old-key" just secrets-rekey club --old-key "$gone"
check "without pointing to secrets-key, which cannot make an old key" \
    bash -c '! grep -qF "just secrets-key" "$0"' "$tmp/refusal"
check "and changes nothing" cmp "$tmp/before" "$secrets"
reset_cluster
check "secrets-rekey encrypts the secrets anew, for the keys of .sops.yaml only" rekeys
rekey_shows_nothing() { ! grep -q 'not-a-real-secret\|AGE-SECRET-KEY' "$STATE/calls" "$tmp/said"; }
check "secrets-rekey shows no secret and no key, in its output or among any arguments" rekey_shows_nothing
cp "$tmp/before" "$own/deploy/production/secrets.enc.env"
public_keys "$key" > "$own/.sops.yaml"
own_rekey() { env -C "$own" just secrets-rekey demo-production --old-key "$old" "$@"; }
refuses "secrets-rekey of the production file wants --production" "only with --production" own_rekey
check "and changes nothing without it" cmp "$tmp/before" "$own/deploy/production/secrets.enc.env"
rekeys_production() {
    own_rekey --production && [[ "$(plain "$key" "$own/deploy/production/secrets.enc.env")" == "$access" ]]
}
check "secrets-rekey --production encrypts the production file anew" rekeys_production

says_it_decrypts() { grep -qF "$secrets decrypts with the key in $key" "$tmp/said"; }
env PATH="$tmp/bin:$PATH" just secrets-rekey club > "$tmp/said" 2>&1
check "secrets-rekey checks that the file decrypts with the current key, and says so" says_it_decrypts
cp "$secrets" "$tmp/before"
unchanged() { cmp "$tmp/before" "$secrets"; }
mv "$key" "$key.away"
refuses "secrets-rekey without the age key says so" "the age key is missing: $key" just secrets-rekey club
check "and still says how to make a first one" grep -qF "make a first one with 'just secrets-key'" "$tmp/refusal"
check "and changes nothing" unchanged
mv "$key.away" "$key"
for file in "$key" "$old"; do
    chmod 640 "$file"
    refuses "secrets-rekey refuses when others can read ${file##*/}" "chmod 600 '$file'" \
        just secrets-rekey club --old-key "$old"
    check "and changes nothing" unchanged
    chmod 600 "$file"
done
refuses "secrets-rekey of a deployment without secrets names the file" \
    "$repo/deploy/demo/secrets.enc.env is missing" just secrets-rekey demo
check "and makes none" test ! -e deploy/demo/secrets.enc.env
# .sops.yaml still names the old key only: the file would be lost to the current one
public_keys "$old" > .sops.yaml
refuses "secrets-rekey refuses a .sops.yaml that does not name the current key" \
    "does not decrypt with the key in $key" just secrets-rekey club
check "and leaves the file as it was" unchanged
public_keys "$key" > .sops.yaml

if [[ $failed -ne 0 ]]; then
    echo "$failed selftest check(s) of secrets failed."
    exit 1
fi
