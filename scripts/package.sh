#!/usr/bin/env bash
# Builds the images of one variant.
#
#   package.sh <variant>
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
known="(variants: $(variants | tr '\n' ' '))"
[[ -n "$variant" ]] || die "usage: just package <variant>   $known"
[[ -f "$REPO_DIR/variants/$variant.toml" ]] || die "no such variant: $variant   $known"

# docker's own output goes to stderr: stdout is for the image names
build() { # build <target>: builds it and prints the image's id
    local iid
    iid="$(mktemp)"
    # no provenance record: it holds the time of the build, and so would
    # change the id of an unchanged image
    DOCKER_BUILDKIT=1 docker build -f "$SKALI_DIR/deploy/images/Dockerfile" --target "$1" \
        --build-arg VARIANT="$variant" \
        --build-arg SKALI_PATH="$(realpath --relative-to="$REPO_DIR" "$SKALI_DIR")" \
        --build-arg NODE_MAJOR="$SKALI_NODE_MAJOR" \
        --build-arg PNPM_MAJOR="$SKALI_PNPM_MAJOR" \
        --build-arg CACHE_ID="$(cksum <<< "$REPO_DIR" | cut -d ' ' -f 1)-$variant" \
        --provenance=false --iidfile "$iid" "$REPO_DIR" >&2 || die "the build of the $1 image failed"
    cat "$iid"
    rm -f "$iid"
}

program="$(build program)" || exit 1
site="$(build site)" || exit 1

# The tag follows the content: it is the start of the image's id (ADR 0026)
name() { # name <image> <id>: tags the image and prints its full name
    local full="$1:${2:7:12}"
    docker tag "$2" "$full"
    echo "$full"
}
full="$(name "skali-$variant" "$program")"
echo "program=$full"
full="$(name "skali-$variant-site" "$site")"
echo "site=$full"
