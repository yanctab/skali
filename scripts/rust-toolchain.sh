#!/usr/bin/env bash
# Installs the Rust version that rust-toolchain.toml pins, with rustfmt and
# clippy, whatever Rust the machine already has. The version is passed by
# name, which an older rustup understands too.
source "$(dirname "$0")/lib.sh"

file="$SKALI_DIR/rust-toolchain.toml"
channel="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$file")"
[[ -n "$channel" ]] || die "$file names no channel"
rustup toolchain install "$channel" --no-self-update --component rustfmt,clippy
