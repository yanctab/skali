#!/usr/bin/env bash
# Secrets in git, encrypted with sops and age (ADR 0035). They are decrypted on
# this machine only.
#
#   secrets.sh key    make this machine's age key, once
#
# No secret may show in what a recipe prints, or among the arguments of a
# process: they go from one program to the next by pipe.
source "$(dirname "$0")/lib.sh"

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
    echo "keep a copy of the file in your password manager: without it the secrets cannot be read"
}

case "${1:-}" in
    key) make_key ;;
    *) die "usage: secrets.sh key" ;;
esac
