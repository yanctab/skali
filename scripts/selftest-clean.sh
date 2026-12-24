#!/usr/bin/env bash
# Tests `just clean` and `just clean-worktrees` the way a variant repo uses
# them, in temporary repos outside this one. Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL="$tmp/gitconfig" GIT_CONFIG_NOSYSTEM=1
git config --global user.name selftest
git config --global user.email selftest@club.example
git config --global init.defaultBranch main
failed=0

check() { # check <name> <command...>
    local name="$1"
    shift
    if "$@" > "$tmp/output" 2>&1; then
        echo "ok   selftest: $name"
    else
        echo "FAIL selftest: $name"
        sed 's/^/     /' "$tmp/output"
        failed=$((failed + 1))
    fi
}

# A repo that imports skali.just, with a bare origin that has its main: sets $main
new_repo() { # new_repo <name>
    main="$tmp/$1/main"
    git init -q "$main"
    printf "import '%s/skali.just'\n" "$skali" > "$main/justfile"
    printf 'target/\n.skali/\nnode_modules/\n' > "$main/.gitignore"
    git -C "$main" add -A
    git -C "$main" commit -qm start
    git clone -q --bare "$main" "$tmp/$1/origin.git"
    git -C "$main" remote add origin "$tmp/$1/origin.git"
    git -C "$main" fetch -q origin
}

clean_removes_target_only() {
    new_repo clean
    mkdir -p "$main/target/debug" "$main/.skali" "$main/node_modules"
    (cd "$main" && just clean) || return 1
    [[ ! -e "$main/target" && -d "$main/.skali" && -d "$main/node_modules" ]]
}
check "just clean removes target/ and leaves .skali/ and node_modules/" clean_removes_target_only

if [[ $failed -ne 0 ]]; then
    exit 1
fi
