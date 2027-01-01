#!/usr/bin/env bash
# Format check and static analysis for the whole repo. Of a variant repo that is
# its own code: skali's, under skali/, is checked in skali.
#
#   lint.sh [--list-old-pages]
#
# --list-old-pages makes eslint-suppressions.json: the written-in texts that the
# pages have today, and their dates, numbers and comparisons without the kit's
# helpers, as a count for each file (ADR 0032). Lint then allows those, and
# `just fmt` shortens the list as pages are moved.
source "$(dirname "$0")/lib.sh"

eslint_flags=()
for flag in "$@"; do
    [[ "$flag" == --list-old-pages ]] || die "usage: just lint [--list-old-pages]"
    [[ ! -e "$REPO_DIR/eslint-suppressions.json" ]] ||
        die "eslint-suppressions.json is there already, and only gets shorter: run 'just fmt'. To make it anew, delete it first"
    eslint_flags=(--suppress-rule skali/page-texts --suppress-rule skali/locale-calls)
done

# The GitHub workflows, at zizmor's default policy: every action is pinned to a
# commit. Offline, so that the result depends on the files only.
if compgen -G "$REPO_DIR/.github/workflows/*.y*ml" > /dev/null; then
    [[ -x "$SKALI_ZIZMOR" && "$("$SKALI_ZIZMOR" --version)" == "zizmor ${SKALI_ZIZMOR_VERSION#v}" ]] ||
        die "zizmor $SKALI_ZIZMOR_VERSION, which checks the workflows, is not installed: run 'just setup'"
    (cd "$REPO_DIR" && "$SKALI_ZIZMOR" --offline --quiet --no-progress --collect=workflows,actions .github) ||
        die "the workflow checker found problems, listed above"
fi

if [[ -f "$REPO_DIR/Cargo.toml" ]]; then
    # The tiles are listed by name, and cargo leaves out one that is not listed
    members="$(cargo metadata --no-deps --format-version 1 --manifest-path "$REPO_DIR/Cargo.toml" |
        jq -r '.packages[].manifest_path')"
    for manifest in "$REPO_DIR"/tiles/*/backend/Cargo.toml; do
        [[ ! -f "$manifest" ]] || grep -qxF -- "$manifest" <<< "$members" ||
            die "$(dirname "${manifest#"$REPO_DIR"/}") is not in the members list of Cargo.toml"
    done
    fmt_scope=(--all)
    clippy_scope=(--workspace)
    clippy_flags=()
    # A variant repo's workspace has skali's crates too (see test.sh)
    if [[ "$REPO_DIR" != "$SKALI_DIR" ]]; then
        fmt_scope=()
        for crate in $(own_crates); do
            fmt_scope+=(-p "$crate")
        done
        clippy_scope=("${fmt_scope[@]}")
        # else clippy also lints the crates of skali's that the repo's use
        clippy_flags=(--no-deps)
    fi
    # Empty in a variant repo with no crates of its own
    if ((${#fmt_scope[@]})); then
        cargo fmt "${fmt_scope[@]}" --check || die "the code is not formatted: run 'just fmt'"
        cargo clippy "${clippy_scope[@]}" --all-targets "${SKALI_NO_DEP_DEBUG[@]}" --quiet -- \
            "${clippy_flags[@]}" -D warnings
    fi
fi

mapfile -t frontend < <(frontend_folders)
if ((${#frontend[@]})); then
    for folder in "${frontend[@]}"; do
        [[ "$folder" != "$REPO_DIR"/tiles/* || -f "$folder/package.json" ]] ||
            die "${folder#"$REPO_DIR"/} has no package.json"
    done
    frontend_install
    cd "$REPO_DIR"
    frontend_prettier --check "${frontend[@]}" ||
        die "the frontend is not formatted: run 'just fmt'"
    # From the repo's root: the paths in eslint-suppressions.json start there
    frontend_eslint --no-error-on-unmatched-pattern "${eslint_flags[@]}" "${frontend[@]}" ||
        die "ESLint found the problems above. If eslint-suppressions.json lists more than is left, run 'just fmt'"
    for folder in "${frontend[@]}"; do
        projects=("$folder"/tsconfig*.json)
        if [[ -f "${projects[0]}" ]]; then
            for project in "${projects[@]}"; do
                "$SKALI_LINT_DIR/node_modules/.bin/tsc" --noEmit -p "$project"
            done
        elif [[ -n "$(find "$folder" -name node_modules -prune -o \( -name '*.ts' -o -name '*.tsx' \) -print)" ]]; then
            die "$folder has no tsconfig.json, so its types cannot be checked"
        fi
    done
fi

while IFS= read -r script; do
    bash -n "$script"
done < <(find "$REPO_DIR/scripts" -name '*.sh' -type f 2> /dev/null | sort)

if [[ -x "$REPO_DIR/scripts/boundary-check.sh" ]]; then
    "$REPO_DIR/scripts/boundary-check.sh"
fi

echo "Lint passed."
