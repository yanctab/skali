#!/usr/bin/env bash
# Installs what is needed to work on this repo, and the git hooks.
# Safe to run again.
source "$(dirname "$0")/lib.sh"

need() {
    command -v "$1" > /dev/null 2>&1
}

installed() { # installed <package>: the apt package is installed
    dpkg-query -W -f='${Status}' "$1" 2> /dev/null | grep -q 'install ok installed'
}

# add_apt_repo <name> <key file> <key url> <repo>: an apt repository
# signed by its own key in /etc/apt/keyrings. The key file's extension
# tells apt the key's format: .asc armored, .gpg binary.
add_apt_repo() {
    local name="$1" key="/etc/apt/keyrings/$2" key_url="$3" repo="$4"
    sudo install -m 0755 -d /etc/apt/keyrings
    curl -fsSL "$key_url" | sudo tee "$key" > /dev/null
    sudo chmod a+r "$key"
    echo "deb [arch=$(dpkg --print-architecture) signed-by=$key] $repo" |
        sudo tee "/etc/apt/sources.list.d/$name.list" > /dev/null
    sudo apt-get update -q
}

need jq || sudo apt-get install -y jq
need psql || sudo apt-get install -y postgresql-client
# Reads the Word and ODT files that are uploaded to the context library
need pandoc || sudo apt-get install -y pandoc
# Reads the PDF files that are uploaded to the context library, each of its
# programs under a memory limit that prlimit sets
need pdftotext && need pdfinfo || sudo apt-get install -y poppler-utils
need prlimit || sudo apt-get install -y util-linux

# Docker from Docker's own apt repository (docker-ce), not Ubuntu's docker.io
if ! installed docker-ce; then
    # Ubuntu's packages conflict with docker-ce; images and volumes in
    # /var/lib/docker are kept
    for old in docker.io docker-doc docker-compose docker-compose-v2 podman-docker; do
        if installed "$old"; then
            sudo apt-get remove -y "$old"
        fi
    done
    # shellcheck disable=SC1091
    distro="$(. /etc/os-release && echo "$ID")"
    # shellcheck disable=SC1091
    codename="$(. /etc/os-release && echo "${UBUNTU_CODENAME:-$VERSION_CODENAME}")"
    add_apt_repo docker docker.asc "https://download.docker.com/linux/$distro/gpg" \
        "https://download.docker.com/linux/$distro $codename stable"
    sudo apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
fi
# Run Docker without sudo; the group takes effect at the next login
if ! id -nG "$USER" | tr ' ' '\n' | grep -qx docker; then
    sudo usermod -aG docker "$USER"
    echo "added $USER to the docker group: log out and in again (or run 'newgrp docker') before 'just db-up'"
fi

# The local cluster: openssl makes its certificate authority, certutil
# (libnss3-tools) adds that authority to the browsers
need openssl || sudo apt-get install -y openssl
need certutil || sudo apt-get install -y libnss3-tools

# k3d, kubectl and helm at the versions of lib.sh, into the user's own
# ~/.local/bin, so they need no sudo; each download is checked against the
# checksum published with it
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

install_cluster_tools() {
    local bin="$HOME/.local/bin" arch tmp url file sum
    arch="$(dpkg --print-architecture)"
    tmp="$(mktemp -d)"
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

    rm -rf "$tmp"
    need k3d && need kubectl && need helm ||
        echo "add $bin to your PATH (or log in again) to use k3d, kubectl and helm"
}
install_cluster_tools

# gh from GitHub's own apt repository: Ubuntu's is too old for GitHub's
# API (it still asks for Projects classic, which GitHub refuses)
if [[ ! -f /etc/apt/sources.list.d/github-cli.list ]]; then
    add_apt_repo github-cli githubcli-archive-keyring.gpg \
        https://cli.github.com/packages/githubcli-archive-keyring.gpg \
        "https://cli.github.com/packages stable main"
    sudo apt-get install -y gh
fi

# rustup, not only cargo: a distribution's own Rust cannot follow the pin
if ! need rustup; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
fi
"$SKALI_DIR/scripts/rust-toolchain.sh"

# Node from NodeSource's apt repository: Ubuntu's can be too old for Vite
# and Vitest, which need 22.12 or later
node_new_enough() {
    need node && node -e 'const [major, minor] = process.versions.node.split(".").map(Number);
        process.exit(major > 22 || (major === 22 && minor >= 12) ? 0 : 1)'
}
if ! node_new_enough; then
    add_apt_repo nodesource nodesource.asc https://deb.nodesource.com/gpgkey/nodesource-repo.gpg.key \
        "https://deb.nodesource.com/node_$SKALI_NODE_MAJOR.x nodistro main"
    sudo apt-get install -y nodejs
fi
# pnpm into the user's own ~/.local, so it needs no sudo
if ! need pnpm; then
    need npm || sudo apt-get install -y npm
    npm install --global --prefix "$HOME/.local" "pnpm@$SKALI_PNPM_MAJOR"
    need pnpm || echo "add $HOME/.local/bin to your PATH (or log in again) to use pnpm"
fi

# The browser of the smoke test (skali only) and the system packages it needs;
# Playwright installs those with sudo
if [[ "$REPO_DIR" == "$SKALI_DIR" ]]; then
    PATH="$HOME/.local/bin:$PATH" frontend_install
    "$SKALI_DIR/frontend/smoke/node_modules/.bin/playwright" install --with-deps --only-shell chromium
fi

# Commit rules are enforced for everyone, people and agents alike
git -C "$REPO_DIR" config core.hooksPath "$(realpath --relative-to="$REPO_DIR" "$SKALI_DIR/scripts/git-hooks")"
echo "git hooks installed from scripts/git-hooks"

# The Claude Code plugins the repo enables (.claude/settings.json)
if need claude; then
    "$SKALI_DIR/scripts/plugins.sh"
else
    echo "claude (Claude Code) is not installed: its plugins were skipped; install it and run 'just setup' again"
fi
