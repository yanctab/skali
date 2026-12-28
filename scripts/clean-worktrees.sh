#!/usr/bin/env bash
# Lists the git worktrees of this repo with branch, state and size, and
# acts on those whose work is done:
#
#   merged  the branch (or detached commit) is on origin/main, or its pull
#           request is merged: the worktree and its branch are removed
#   closed  its pull request was closed unmerged: only target/ is deleted,
#           unless --closed removes these too
#
#   clean-worktrees.sh [--dry-run] [--targets-only] [--closed]
#
# --targets-only deletes only the target/ folders and removes nothing.
#
# Pull requests are asked of gh; without it only origin/main counts.
# Never touched: the main checkout, the current worktree, a locked one, one
# with uncommitted changes, one that a running process works in, and one
# that holds another worktree.
source "$(dirname "$0")/lib.sh"
source "$(dirname "$0")/gitea-lib.sh"

usage="usage: just clean-worktrees [--dry-run] [--targets-only] [--closed]"
dry_run=false
remove_closed=false
targets_only=false
while (($#)); do
    case "$1" in
        --dry-run) dry_run=true ;;
        --closed) remove_closed=true ;;
        --targets-only) targets_only=true ;;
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

# Linux tells each process's working directory; elsewhere we have to ask
knows_processes=false
[[ -e /proc/self/cwd ]] && knows_processes=true

in_use() { # in_use <folder>: a running process has it as its working directory
    local link cwd
    for link in /proc/[0-9]*/cwd; do
        cwd="$(readlink "$link" 2> /dev/null)" || continue
        [[ "$cwd" == "$1" || "$cwd" == "$1"/* ]] && return 0
    done
    return 1
}

confirmed() { # confirmed <folder> <action>
    local answer=""
    $knows_processes && return 0
    read -r -p "cannot check whether $1 is in use; $2? [y/N] " answer || return 1
    [[ "$answer" == [yY]* ]]
}

# What GitHub, or Gitea, says about the pull requests of a branch: merged, closed or nothing.
# A pull request counts only if it has every commit of the branch, and an
# open one keeps the branch as it is.
pull_request_state() { # pull_request_state <branch> <head commit>
    local requests state oid found=""
    if work_is_on_gitea; then
        command -v gt > /dev/null 2>&1 || return 0
        requests="$(gitea_pulls "$1" 2> /dev/null)" || return 0
        # a branch from before the move has its pull request on GitHub
        [[ "$requests" != "[]" ]] ||
            requests="$(gh pr list --repo "$(releases_url)" --head "$1" --state all --json state,headRefOid 2> /dev/null)" || return 0
    else
        command -v gh > /dev/null 2>&1 || return 0
        requests="$(cd "$current" && gh pr list --head "$1" --state all --json state,headRefOid 2> /dev/null)" || return 0
    fi
    while read -r state oid; do
        [[ "$state" == OPEN ]] && return 0
        git -C "$current" merge-base --is-ancestor "$2" "$oid" 2> /dev/null || continue
        case "$state" in
            MERGED) found=merged ;;
            CLOSED) [[ "$found" == merged ]] || found=closed ;;
        esac
    done < <(jq -r '.[] | "\(.state) \(.headRefOid)"' <<< "$requests")
    echo "$found"
}

# Sets state (merged, closed or left) and why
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
    elif $knows_processes && in_use "$path"; then
        why="in use by a running process"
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
        [[ -n "${branches[$1]}" ]] || return 0
        case "$(pull_request_state "${branches[$1]}" "$head")" in
            merged) state=merged why="" ;;
            closed) state=closed why="" ;;
        esac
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
        closed)
            action="delete target/"
            $remove_closed && action="remove"
            ;;
        *) action="" ;;
    esac
    [[ -n "$action" ]] && $targets_only && action="delete target/"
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
    printf '%8s  %-40s  %s  %s\n' "$(human "${size["$path"]:-0}")" "$text" \
        "${branch:-(detached ${heads[$i]:0:7})}" "$path"
    if [[ -n "$action" ]] && ! $dry_run && confirmed "$path" "$action"; then
        if [[ "$action" == remove ]]; then
            remove_worktree "$path" "$branch" || failed=$((failed + 1))
        else
            rm -rf "$path/target" || failed=$((failed + 1))
        fi
    fi
done

echo "total: $(human "$total") in ${#paths[@]} worktrees, $(human "$acted") in those to act on"
((failed == 0)) || die "$failed worktree(s) could not be cleaned"
