#!/usr/bin/env bash
# Installs k3d, kubectl and helm, at the versions of lib.sh, into the user's own
# ~/.local/bin, so they need no sudo. Each download is checked against the
# checksum published with it. Called by setup.sh.
source "$(dirname "$0")/lib.sh"

has_version() { # has_version <version> <command...>: the command reports it
    local version="$1" out
    shift
    out="$("$@" 2> /dev/null)" && [[ "$out" == *"$version"* ]]
}

download() { # download <url> <file> <sha256>
    curl --proto '=https' --tlsv1.2 -fsSL -o "$2" "$1"
    echo "$3  $2" | sha256sum --check --quiet - || die "wrong checksum for $1"
}

checksum_of() { # checksum_of <url> [name]: the checksum (of that file) listed at the url
    curl --proto '=https' --tlsv1.2 -fsSL "$1" |
        awk -v name="${2:-}" 'name == "" || $2 == name || $2 ~ "/" name "$" { print $1; exit }'
}

bin="$HOME/.local/bin"
arch="$(dpkg --print-architecture)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$bin"

if ! has_version "$SKALI_K3D_VERSION" "$bin/k3d" version; then
    url="https://github.com/k3d-io/k3d/releases/download/$SKALI_K3D_VERSION"
    sum="$(checksum_of "$url/checksums.txt" "k3d-linux-$arch")"
    download "$url/k3d-linux-$arch" "$tmp/k3d" "$sum"
    install -m 0755 "$tmp/k3d" "$bin/k3d"
fi

if ! has_version "$SKALI_KUBECTL_VERSION" "$bin/kubectl" version --client; then
    url="https://dl.k8s.io/release/$SKALI_KUBECTL_VERSION/bin/linux/$arch/kubectl"
    sum="$(checksum_of "$url.sha256")"
    download "$url" "$tmp/kubectl" "$sum"
    install -m 0755 "$tmp/kubectl" "$bin/kubectl"
fi

if ! has_version "$SKALI_HELM_VERSION" "$bin/helm" version --short; then
    file="helm-$SKALI_HELM_VERSION-linux-$arch.tar.gz"
    sum="$(checksum_of "https://get.helm.sh/$file.sha256sum")"
    download "https://get.helm.sh/$file" "$tmp/$file" "$sum"
    tar -xzf "$tmp/$file" -C "$tmp" "linux-$arch/helm"
    install -m 0755 "$tmp/linux-$arch/helm" "$bin/helm"
fi

[[ ":$PATH:" == *":$bin:"* ]] || echo "add $bin to your PATH (or log in again) to use k3d, kubectl and helm"
