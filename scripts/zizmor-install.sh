#!/usr/bin/env bash
# Installs zizmor, the checker of the GitHub workflows, at the version of lib.sh
# into the user's own ~/.local/bin, and checks the download against the checksum
# kept there. Called by setup.sh and by CI.
source "$(dirname "$0")/lib.sh"

if has_version "${SKALI_ZIZMOR_VERSION#v}" "$SKALI_ZIZMOR" --version; then
    exit 0
fi

case "$(uname -m)" in
    x86_64) arch=x86_64 sum="$SKALI_ZIZMOR_SHA256_AMD64" ;;
    aarch64) arch=aarch64 sum="$SKALI_ZIZMOR_SHA256_ARM64" ;;
    *) die "there is no zizmor for $(uname -m)" ;;
esac
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
file="zizmor-$arch-unknown-linux-gnu.tar.gz"
download "https://github.com/zizmorcore/zizmor/releases/download/$SKALI_ZIZMOR_VERSION/$file" "$tmp/$file" "$sum"
tar -xzf "$tmp/$file" -C "$tmp" zizmor
mkdir -p "$(dirname "$SKALI_ZIZMOR")"
install -m 0755 "$tmp/zizmor" "$SKALI_ZIZMOR"
echo "installed zizmor $SKALI_ZIZMOR_VERSION"
