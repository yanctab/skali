#!/usr/bin/env bash
# Format check and static analysis for the whole repo.
source "$(dirname "$0")/lib.sh"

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
    cargo fmt --all --check || die "the code is not formatted: run 'just fmt'"
    cargo clippy --workspace --all-targets "${SKALI_NO_DEP_DEBUG[@]}" --quiet -- -D warnings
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
    frontend_eslint --no-error-on-unmatched-pattern "${frontend[@]}"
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
