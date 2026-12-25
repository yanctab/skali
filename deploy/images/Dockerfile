# syntax=docker/dockerfile:1
# check=skip=InvalidDefaultArgInFrom
# (NODE_MAJOR has no default on purpose: scripts/lib.sh alone names it)
# The images of one variant, built by scripts/package.sh with the repo being
# built as context. Build arguments:
#   VARIANT     the variant to build
#   SKALI_PATH  where skali is in the context: `.`, or `skali`
#   NODE_MAJOR, PNPM_MAJOR  as scripts/lib.sh has them
#   CACHE_ID   tells the build output of one repo and variant from another's

# The build and the program stage share a Debian release, so the libraries match
ARG DEBIAN_RELEASE=trixie
ARG NODE_MAJOR

FROM node:${NODE_MAJOR}-${DEBIAN_RELEASE}-slim AS build
ARG PNPM_MAJOR
ARG VARIANT
ARG SKALI_PATH
ARG CACHE_ID
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo
ENV PATH=/usr/local/cargo/bin:$PATH
ENV npm_config_store_dir=/pnpm-store
RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl gcc jq libc6-dev && \
    rm -rf /var/lib/apt/lists/*
RUN npm install --global "pnpm@${PNPM_MAJOR}"
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
    sh -s -- -y --no-modify-path --default-toolchain none
WORKDIR /src
COPY . .
# skali's own release build. A cache mount is not part of the image, so the
# results are copied out of target/ here. A variant repo that has not linked
# rust-toolchain.toml gets skali's.
RUN --mount=type=cache,target=/usr/local/rustup,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/pnpm-store \
    --mount=type=cache,id=skali-target-${CACHE_ID},target=/src/target,sharing=locked \
    export REPO_DIR=/src INVOCATION_DIR=/src && \
    SKALI_DIR="$(realpath "/src/${SKALI_PATH}")" && export SKALI_DIR && \
    { [ -e rust-toolchain.toml ] || cp "$SKALI_DIR/rust-toolchain.toml" .; } && \
    rustup set profile minimal && \
    "$SKALI_DIR/scripts/rust-toolchain.sh" && \
    "$SKALI_DIR/scripts/build.sh" "${VARIANT}" --release && \
    mkdir /out && \
    cp "target/variant/${VARIANT}/release/skali" /out/skali && \
    cp -r "target/variant/${VARIANT}/frontend" /out/site

FROM debian:${DEBIAN_RELEASE}-slim AS program
# The programs that read uploaded documents (ADR 0023): pandoc for Word and
# ODT, poppler for PDF, prlimit (util-linux) for the memory limit
RUN apt-get update && \
    apt-get install -y --no-install-recommends pandoc poppler-utils util-linux && \
    rm -rf /var/lib/apt/lists/*
COPY --from=build /out/skali /usr/local/bin/skali
# A number, so that Kubernetes can tell that it is not root
USER 10001:10001
ENTRYPOINT ["skali"]

FROM nginxinc/nginx-unprivileged:stable-alpine AS site
ARG SKALI_PATH
# in place of the base image's own server
COPY ${SKALI_PATH}/deploy/images/site.conf /etc/nginx/conf.d/default.conf
COPY --from=build /out/site /usr/share/nginx/html
# A number, so that Kubernetes can tell that it is not root
USER 101:101
