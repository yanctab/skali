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
    printf 'target/\n.skali/\nnode_modules/\n.claude/\n' > "$main/.gitignore"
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

# Brings origin's main up to the local one
publish() {
    git -C "${main%/main}/origin.git" fetch -q "$main" main:main
    git -C "$main" fetch -q origin
}

# A worktree on a new branch: sets $wt. Every worktree has a target/ folder.
add_worktree() { # add_worktree <branch>
    wt="$main/.claude/worktrees/$1"
    git -C "$main" worktree add -q -b "$1" "$wt" main
    mkdir -p "$wt/target/debug"
}

commit_in() { # commit_in <folder> <file>
    echo "$2" > "$1/$2"
    git -C "$1" add "$2"
    git -C "$1" commit -qm "add $2"
}

has_branch() {
    git -C "$main" rev-parse -q --verify "refs/heads/$1" > /dev/null
}

# One merged worktree, one unmerged and one with uncommitted changes
three_worktrees() { # three_worktrees <repo name>
    new_repo "$1"
    add_worktree merged
    commit_in "$wt" one
    git -C "$main" merge -q --ff-only merged
    publish
    add_worktree unmerged
    commit_in "$wt" two
    add_worktree dirty
    echo draft > "$wt/draft"
}

worktrees() {
    echo "$main/.claude/worktrees"
}

# The line of the listing about a branch
row() { # row <branch>
    grep -E "  $1( |$)" "$tmp/listing"
}

clean_worktrees() { # clean_worktrees [flags...]
    (cd "$main" && just clean-worktrees "$@") > "$tmp/listing" 2>&1 || { cat "$tmp/listing"; return 1; }
    cat "$tmp/listing"
}

dry_run_lists_and_removes_nothing() {
    three_worktrees dry
    clean_worktrees --dry-run || return 1
    [[ "$(grep -c 'would remove' "$tmp/listing")" == 1 ]] || return 1
    row merged | grep -qE '^ *[0-9.]+[KMGT] +merged: would remove +merged' || return 1
    row unmerged | grep -q 'left alone' || return 1
    row dirty | grep -q 'uncommitted changes' || return 1
    grep -qE '^total: [0-9.]+[KMGT] in 4 worktrees' "$tmp/listing" || return 1
    [[ -d "$(worktrees)/merged/target" ]] && has_branch merged
}
check "clean-worktrees --dry-run lists only the merged worktree as removable and removes nothing" \
    dry_run_lists_and_removes_nothing

removes_only_the_merged_one() {
    three_worktrees real
    clean_worktrees || return 1
    [[ ! -e "$(worktrees)/merged" ]] && ! has_branch merged || return 1
    [[ -d "$(worktrees)/unmerged/target" && -d "$(worktrees)/dirty/target" ]] && has_branch unmerged && has_branch dirty
}
check "clean-worktrees removes only the merged worktree and its branch" removes_only_the_merged_one

# A variant repo's worktree may hold an initialized submodule, which git
# only removes when forced
removes_a_worktree_with_a_submodule() {
    new_repo part
    local part="$main"
    new_repo sub
    git -C "$main" -c protocol.file.allow=always submodule add -q "$part" part || return 1
    git -C "$main" commit -qm part
    publish
    add_worktree merged
    git -C "$wt" -c protocol.file.allow=always submodule update -q --init || return 1
    clean_worktrees || return 1
    [[ ! -e "$wt" ]] && ! has_branch merged
}
check "clean-worktrees removes a merged worktree that holds a submodule" removes_a_worktree_with_a_submodule

skips_a_worktree_in_use() {
    new_repo busy
    add_worktree merged
    mkdir "$wt/sub"
    local pid rc=0
    (cd "$wt/target/debug" && exec sleep 60) &
    pid=$!
    until [[ "$(readlink "/proc/$pid/cwd")" == "$wt/target/debug" ]]; do sleep 0.1; done
    clean_worktrees || rc=1
    kill "$pid"
    ((rc == 0)) && row merged | grep -q 'left alone: in use' && [[ -d "$wt/target" ]] && has_branch merged
}
if [[ -e /proc/self/cwd ]]; then
    check "clean-worktrees skips a worktree that a running process works in" skips_a_worktree_in_use
fi

# A stand-in for gh (a system boundary): the pull requests of a branch are
# in $FAKE_GH/<branch>.json
export FAKE_GH="$tmp/gh"
mkdir -p "$FAKE_GH/bin"
cat > "$FAKE_GH/bin/gh" <<'STUB'
#!/usr/bin/env bash
while (($#)); do
    [[ "$1" == --head ]] && branch="$2"
    shift
done
cat "$FAKE_GH/$branch.json" 2> /dev/null || echo '[]'
STUB
chmod +x "$FAKE_GH/bin/gh"
export PATH="$FAKE_GH/bin:$PATH"

pull_request() { # pull_request <branch> <MERGED|CLOSED|OPEN> <head commit>
    printf '[{"state": "%s", "headRefOid": "%s"}]\n' "$2" "$3" > "$FAKE_GH/$1.json"
}

# Branches that are not on origin/main, each with a pull request: squashed
# (merged), closed, open, and moved (merged, but committed to since)
pull_requests() { # pull_requests <repo name>
    new_repo "$1"
    local branch state
    for branch in squashed:MERGED closed:CLOSED open:OPEN moved:MERGED; do
        state="${branch#*:}" branch="${branch%:*}"
        add_worktree "$branch"
        commit_in "$wt" "$branch-file"
        pull_request "$branch" "$state" "$(git -C "$wt" rev-parse HEAD)"
    done
    commit_in "$wt" later
}

kept() { # kept <branch>: worktree and branch are still there
    [[ -e "$(worktrees)/$1/.git" ]] && has_branch "$1"
}

removed() { # removed <branch>
    [[ ! -e "$(worktrees)/$1" ]] && ! has_branch "$1"
}

follows_the_pull_requests() {
    pull_requests gh
    clean_worktrees || return 1
    removed squashed && kept open && [[ -d "$(worktrees)/open/target" ]] || return 1
    # committed to after the merge: that work is nowhere else
    kept moved && [[ -d "$(worktrees)/moved/target" ]] || return 1
    kept closed && [[ ! -e "$(worktrees)/closed/target" ]]
}
check "clean-worktrees removes a squash-merged worktree and keeps a closed one without its target/" \
    follows_the_pull_requests

closed_removes_closed_worktrees() {
    pull_requests closed
    clean_worktrees --closed || return 1
    removed closed && removed squashed && kept open && kept moved
}
check "clean-worktrees --closed removes a closed worktree and its branch" closed_removes_closed_worktrees

targets_only_removes_no_worktree() {
    pull_requests targets
    clean_worktrees --targets-only --closed || return 1
    local branch
    for branch in squashed closed; do
        kept "$branch" && [[ ! -e "$(worktrees)/$branch/target" ]] || return 1
    done
    [[ -d "$(worktrees)/open/target" && -d "$(worktrees)/moved/target" ]]
}
check "clean-worktrees --targets-only deletes only target/ folders" targets_only_removes_no_worktree

# A PATH with what the recipe needs and no gh
without_gh_only_origin_main_counts() {
    pull_requests nogh
    add_worktree merged
    local bin="$tmp/nogh-bin" tool
    mkdir -p "$bin"
    for tool in just sh bash env git jq du sort xargs awk readlink dirname rm cat grep sed tr; do
        ln -s "$(command -v "$tool")" "$bin/$tool"
    done
    PATH="$bin" clean_worktrees --closed || return 1
    removed merged && kept squashed && kept closed && [[ -d "$(worktrees)/closed/target" ]]
}
check "clean-worktrees without gh acts only on what is on origin/main" without_gh_only_origin_main_counts

never_touches_main_or_current() {
    new_repo current
    add_worktree here
    local here="$wt"
    add_worktree merged
    mkdir "$main/target"
    (cd "$here" && just clean-worktrees) > "$tmp/listing" 2>&1 || { cat "$tmp/listing"; return 1; }
    cat "$tmp/listing"
    removed merged && kept here && [[ -d "$here/target" && -d "$main/target" ]] && has_branch main
}
check "clean-worktrees never touches the main checkout or the current worktree" never_touches_main_or_current

if [[ $failed -ne 0 ]]; then
    exit 1
fi
