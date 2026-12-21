#!/usr/bin/env bash
# Installs what is needed to work on this repo, and the git hooks.
# Safe to run again.
source "$(dirname "$0")/lib.sh"

need() {
    command -v "$1" > /dev/null 2>&1
}

need jq || sudo apt-get install -y jq
need docker || sudo apt-get install -y docker.io
need gh || sudo apt-get install -y gh

if ! need cargo; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
fi
rustup component add rustfmt clippy

# Commit rules are enforced for everyone, people and agents alike
git -C "$REPO_DIR" config core.hooksPath "$(realpath --relative-to="$REPO_DIR" "$SKALI_DIR/scripts/git-hooks")"
echo "git hooks installed from scripts/git-hooks"
