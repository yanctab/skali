#!/usr/bin/env bash
# Builds the images of one variant.
#
#   package.sh <variant>
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
known="(variants: $(variants | tr '\n' ' '))"
[[ -n "$variant" ]] || die "usage: just package <variant>   $known"
[[ -f "$REPO_DIR/variants/$variant.toml" ]] || die "no such variant: $variant   $known"
