#!/usr/bin/env bash
# skali is generic: nothing in this repo may name a customer.
#
# The words to look for are themselves customer names, so they are not in
# the repo. They come from SKALI_BOUNDARY_WORDS (comma separated; a CI
# secret), from the user's list, ~/.config/skali/boundary-words (or under
# XDG_CONFIG_HOME), which every clone and worktree reads, and from the
# checkout's untracked file .boundary-words: all together, one word per line
# in the files. With none of them, the check is skipped and says so.
source "$(dirname "$0")/lib.sh"

words=()
if [[ -n "${SKALI_BOUNDARY_WORDS:-}" ]]; then
    IFS=',' read -r -a words <<< "$SKALI_BOUNDARY_WORDS"
fi
user_list="${XDG_CONFIG_HOME:-$HOME/.config}/skali/boundary-words"
for list in "$user_list" "$REPO_DIR/.boundary-words"; do
    [[ -f "$list" ]] || continue
    # the last line counts also without a newline
    while IFS= read -r word || [[ -n "$word" ]]; do
        [[ -n "$word" && "$word" != \#* ]] && words+=("$word")
    done < "$list"
done

if [[ ${#words[@]} -eq 0 ]]; then
    echo "boundary check skipped: no words given (SKALI_BOUNDARY_WORDS, $user_list or .boundary-words)"
    exit 0
fi

found=0
for word in "${words[@]}"; do
    word="$(sed 's/^[[:space:]]*//; s/[[:space:]]*$//' <<< "$word")"
    [[ -n "$word" ]] || continue
    # tracked and new files only; never print the word itself
    hits="$(cd "$REPO_DIR" && git grep -l -i -F -e "$word" --untracked -- . ':!.boundary-words' 2> /dev/null || true)"
    if [[ -n "$hits" ]]; then
        echo "boundary: a customer-specific word appears in:" >&2
        sed 's/^/  /' <<< "$hits" >&2
        found=1
    fi
done

[[ $found -eq 0 ]] || die "skali must not name a customer (ADR 0003, boundary rules)"
echo "boundary check passed (${#words[@]} word(s))"
