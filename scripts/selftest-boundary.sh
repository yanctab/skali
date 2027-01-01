#!/usr/bin/env bash
# Tests the boundary check (ADR 0003) in a temporary repo with a worktree, with
# a made-up word. The user's config folder is a temporary one, so the machine's
# own list is never read. Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR SKALI_BOUNDARY_WORDS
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

# A repo and a worktree of it, with no .boundary-words in either
repo="$tmp/repo"
worktree="$tmp/worktree"
git init -q "$repo"
echo 'nothing here' > "$repo/readme"
git -C "$repo" add readme
git -C "$repo" -c user.name=selftest -c user.email=selftest@example.org commit -qm start
git -C "$repo" worktree add -q "$worktree"

# user_list <line...>: writes the user's list
user_list() {
    mkdir -p "$tmp/config/skali"
    printf '%s\n' "$@" > "$tmp/config/skali/boundary-words"
}

# boundary <checkout>: runs the check there
boundary() {
    env REPO_DIR="$1" HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config" \
        "$skali/scripts/boundary-check.sh"
}

# fails_naming <checkout> <file...>: the check fails there and names the files
fails_naming() {
    local checkout="$1" file said
    shift
    if said="$(boundary "$checkout" 2>&1)"; then
        echo "the check passed: $said"
        return 1
    fi
    for file in "$@"; do
        grep -qx "  $file" <<< "$said" || { echo "$file is not named: $said"; return 1; }
    done
}

# The made-up words
word=zorblatt
checkout_word=quindle
secret_word=vexmoor

users_list_in_a_worktree() {
    local status=0
    user_list "$word"
    echo "the $word club" > "$worktree/new-file"
    fails_naming "$worktree" new-file || status=1
    git -C "$worktree" add new-file
    fails_naming "$worktree" new-file || status=1
    git -C "$worktree" rm -qf new-file
    return "$status"
}
check "the boundary check reads the user's list in a worktree" users_list_in_a_worktree

all_sources_together() {
    local status=0
    user_list "$word"
    # with no newline at the end, as an editor may leave it
    printf '%s' "$checkout_word" > "$worktree/.boundary-words"
    echo "the $word club" > "$worktree/from-user"
    echo "the $checkout_word club" > "$worktree/from-checkout"
    echo "the $secret_word club" > "$worktree/from-secret"
    SKALI_BOUNDARY_WORDS="$secret_word" fails_naming "$worktree" \
        from-user from-checkout from-secret || status=1
    rm "$worktree"/from-* "$worktree/.boundary-words"
    return "$status"
}
check "the boundary check uses the words of all its sources together" all_sources_together

comments_and_empty_lines() {
    local status=0 said
    # the comment and the empty line would each match the file, were they words
    user_list '# user note' '' "$word"
    printf '%s\n' '# checkout note' '' "$checkout_word" > "$worktree/.boundary-words"
    printf '# user note\n\n# checkout note\n' > "$worktree/comments"
    said="$(boundary "$worktree" 2>&1)" || { echo "the check failed: $said"; status=1; }
    [[ "$said" == "boundary check passed (2 word(s))" ]] || { echo "$said"; status=1; }
    rm "$worktree/comments" "$worktree/.boundary-words"
    return "$status"
}
check "the boundary check ignores empty lines and comments in both lists" comments_and_empty_lines

names_files_never_words() {
    local status=0 said
    user_list "$word"
    echo "the ${word^^} club" > "$worktree/new-file"
    said="$(boundary "$worktree" 2>&1)" && status=1
    grep -qx '  new-file' <<< "$said" || status=1
    ! grep -qi "$word" <<< "$said" || status=1
    [[ "$status" == 0 ]] || echo "$said"
    rm "$worktree/new-file"
    return "$status"
}
check "the boundary check names the files with a hit, never the word" names_files_never_words

skips_and_names_the_places() {
    local said
    rm -rf "$tmp/config"
    said="$(boundary "$worktree" 2>&1)" || { echo "the check failed: $said"; return 1; }
    [[ "$said" == "boundary check skipped: no words given (SKALI_BOUNDARY_WORDS, $tmp/config/skali/boundary-words or .boundary-words)" ]] ||
        { echo "$said"; return 1; }
}
check "the boundary check without words is skipped and names all three places" skips_and_names_the_places

# Without XDG_CONFIG_HOME the user's list is under ~/.config
list_under_home() {
    local status=0
    mkdir -p "$tmp/home/.config/skali"
    echo "$word" > "$tmp/home/.config/skali/boundary-words"
    echo "the $word club" > "$worktree/new-file"
    boundary() { env -u XDG_CONFIG_HOME REPO_DIR="$1" HOME="$tmp/home" "$skali/scripts/boundary-check.sh"; }
    fails_naming "$worktree" new-file || status=1
    rm "$worktree/new-file"
    return "$status"
}
check "the boundary check reads the user's list under ~/.config" list_under_home

if [[ $failed -ne 0 ]]; then
    echo "$failed boundary check selftest check(s) failed."
    exit 1
fi
