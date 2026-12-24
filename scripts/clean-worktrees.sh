#!/usr/bin/env bash
# Lists the git worktrees of this repo with branch, state and size, and
# removes those whose work is merged into origin/main.
#
#   clean-worktrees.sh [--dry-run]
#
# Never touched: the main checkout, the current worktree, a locked one, one
# with uncommitted changes, and one that holds another worktree.
source "$(dirname "$0")/lib.sh"

usage="usage: just clean-worktrees [--dry-run]"
dry_run=false
while (($#)); do
    case "$1" in
        --dry-run) dry_run=true ;;
        *) die "unknown option '$1': $usage" ;;
    esac
    shift
done

current="$(cd "$REPO_DIR" && pwd -P)"
# Without this, git would walk up to an enclosing repo and clean its worktrees
[[ "$(git -C "$current" rev-parse --show-toplevel)" == "$current" ]] ||
    die "$current is not the top of a git checkout"

# The worktrees, the main checkout first, as git lists them
paths=() branches=() heads=() locked=()
while IFS= read -r line; do
    case "$line" in
        "worktree "*)
            paths+=("${line#worktree }")
            branches+=("") heads+=("") locked+=(false)
            ;;
        "HEAD "*) heads[-1]="${line#HEAD }" ;;
        "branch "*) branches[-1]="${line#branch refs/heads/}" ;;
        locked*) locked[-1]=true ;;
    esac
done < <(git -C "$current" worktree list --porcelain)

# Sizes in KB. One du over all, the deepest first, counts a worktree that
# lies inside another only once.
declare -A size
while IFS=$'\t' read -r kb path; do
    size["$path"]=$kb
done < <(printf '%s\0' "${paths[@]}" | LC_ALL=C sort -rz | xargs -0 du -sk 2> /dev/null || true)

human() { # human <KB>
    awk -v kb="$1" 'BEGIN { split("K M G T", unit); i = 1
        while (kb >= 1024 && i < 4) { kb /= 1024; i++ }
        printf "%.1f%s", kb, unit[i] }'
}

holds_a_worktree() { # holds_a_worktree <folder>
    local other
    for other in "${paths[@]}"; do
        [[ "$other" == "$1"/* ]] && return 0
    done
    return 1
}

# Sets state (merged or left) and why
classify() { # classify <index>
    local path="${paths[$1]}" head="${heads[$1]}" changes
    state=left
    if (($1 == 0)); then
        why="main checkout"
    elif [[ "$path" == "$current" ]]; then
        why="current worktree"
    elif ${locked[$1]}; then
        why="locked"
    elif [[ ! -d "$path" ]]; then
        why="folder is missing"
    elif holds_a_worktree "$path"; then
        why="holds another worktree"
    elif ! changes="$(git -C "$path" status --porcelain --untracked-files=normal --ignore-submodules=none)"; then
        why="git status fails"
    elif [[ -n "$changes" ]]; then
        why="uncommitted changes"
    elif git -C "$current" merge-base --is-ancestor "$head" refs/remotes/origin/main 2> /dev/null; then
        state=merged why=""
    else
        why="not merged"
    fi
}

remove_worktree() { # remove_worktree <path> <branch>
    local force=()
    # git refuses to remove a worktree with submodules unless forced; its
    # changes, the submodules' too, were checked above
    [[ -n "$(git -C "$1" submodule status 2> /dev/null | grep -v '^-' || true)" ]] && force=(--force)
    git -C "$current" worktree remove "${force[@]}" "$1" || return 1
    if [[ -n "$2" && "$2" != main ]]; then
        git -C "$current" branch -q -D "$2"
    fi
}

total=0 acted=0 failed=0
for i in "${!paths[@]}"; do
    path="${paths[$i]}" branch="${branches[$i]}"
    classify "$i"
    total=$((total + ${size["$path"]:-0}))
    case "$state" in
        merged) action="remove" ;;
        *) action="" ;;
    esac
    if [[ -z "$action" ]]; then
        text="left alone: $why"
    else
        acted=$((acted + ${size["$path"]:-0}))
        if $dry_run; then
            text="$state: would $action"
        else
            text="$state: $action"
        fi
    fi
    printf '%8s  %-36s %s  %s\n' "$(human "${size["$path"]:-0}")" "$text" \
        "${branch:-(detached ${heads[$i]:0:7})}" "$path"
    if [[ -n "$action" ]] && ! $dry_run; then
        remove_worktree "$path" "$branch" || failed=$((failed + 1))
    fi
done

echo "total: $(human "$total") in ${#paths[@]} worktrees, $(human "$acted") in those to act on"
((failed == 0)) || die "$failed worktree(s) could not be cleaned"
