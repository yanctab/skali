#!/usr/bin/env bash
# Makes this machine and the user's browsers trust the local cluster's
# certificate authority (ADR 0026). Only the certificate is added, never the key.
source "$(dirname "$0")/lib.sh"

certificate="$SKALI_AUTHORITY_DIR/ca.crt"
[[ -f "$certificate" ]] || die "there is no local certificate authority yet: run 'just cluster-up' first"
command -v certutil > /dev/null 2>&1 || die "certutil is not installed: run 'just setup'"
command -v update-ca-certificates > /dev/null 2>&1 || [[ -x /usr/sbin/update-ca-certificates ]] ||
    die "update-ca-certificates is not there: cluster-trust knows the trust store of Ubuntu and Debian only"

name="skali local authority"
# where update-ca-certificates takes a machine's own certificates from
system_certificate=/usr/local/share/ca-certificates/skali-local-authority.crt

# The browsers' own stores: the one Chrome and Chromium share, a Chromium
# snap's, and each Firefox profile's, also a snap's or a flatpak's
stores=("$HOME/.pki/nssdb")
[[ -d "$HOME/snap/chromium" ]] && stores+=("$HOME/snap/chromium/current/.pki/nssdb")
for folder in "$HOME/.mozilla/firefox" "${XDG_CONFIG_HOME:-$HOME/.config}/mozilla/firefox" \
    "$HOME/snap/firefox/common/.mozilla/firefox" "$HOME/.var/app/org.mozilla.firefox/.mozilla/firefox"; do
    for database in "$folder"/*/cert9.db; do
        [[ -f "$database" ]] && stores+=("$(dirname "$database")")
    done
done

echo "This makes the certificate authority '$name' trusted on this machine."
echo "It can sign for localhost names only. Its certificate is added to:"
echo "  $system_certificate (the machine, for curl and other programs)"
printf '  %s (a browser)\n' "${stores[@]}"
echo "sudo will ask for your password, for the machine's part only."

sudo install -m 0644 "$certificate" "$system_certificate"
sudo update-ca-certificates

for store in "${stores[@]}"; do
    if [[ ! -f "$store/cert9.db" ]]; then
        mkdir -p -m 700 "$store"
        certutil -N -d "sql:$store" --empty-password
    fi
    # an authority made anew has the same name: the old one goes first
    while certutil -D -d "sql:$store" -n "$name" > /dev/null 2>&1; do :; done
    certutil -A -d "sql:$store" -n "$name" -t C,, -i "$certificate"
done

echo "Done. Restart open browsers."
