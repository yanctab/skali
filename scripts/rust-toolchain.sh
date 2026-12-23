#!/usr/bin/env bash
# Installs the Rust version that rust-toolchain.toml pins, with rustfmt and
# clippy, whatever Rust the machine already has. The version is passed by
# name, which an older rustup understands too.
source "$(dirname "$0")/lib.sh"

# rustup looks for the file from the folder a build runs in, so a variant repo
# has its own: a link to skali's, which follows the submodule
file="$REPO_DIR/rust-toolchain.toml"
if [[ ! -f "$file" ]]; then
    file="$SKALI_DIR/rust-toolchain.toml"
    echo "warning: this repo has no rust-toolchain.toml, so its builds do not use skali's Rust version;" \
        "link it: ln -s ${SKALI_DIR#"$REPO_DIR"/}/rust-toolchain.toml rust-toolchain.toml" >&2
fi
channel="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$file")"
[[ -n "$channel" ]] || die "$file names no channel"
rustup toolchain install "$channel" --no-self-update --component rustfmt,clippy
