#!/usr/bin/env bash
# Tests `just github-settings` against recorded answers from GitHub. gh is a stand-in (a system
# boundary): nothing here reaches GitHub. Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
recorded="$skali/scripts/testdata/github-settings"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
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

# The stand-in: a GET answers from the folder $GH_ANSWERS, one file per path (a .error file: GitHub
# refuses). A write is recorded and then changes those answers, as GitHub would.
mkdir -p "$tmp/bin"
cat > "$tmp/bin/gh" <<'STUB'
#!/usr/bin/env bash
method=GET path="" input=""
shift # api
while [[ $# -gt 0 ]]; do
    case "$1" in
        --method) method="$2"; shift ;;
        --input) input="$(cat)"; shift ;;
        --paginate) ;;
        *) path="$1" ;;
    esac
    shift
done
file="${path%%\?*}"
file="${file#repos/yanctab/}"
file="$GH_ANSWERS/${file//\//_}"
if [[ "$method" == GET ]]; then
    if [[ -e "$file.error" ]]; then
        echo "gh: $(cat "$file.error")" >&2
        exit 1
    fi
    cat "$file.json" 2> /dev/null || { echo "gh: Not Found (HTTP 404)" >&2; exit 1; }
    exit 0
fi
echo "$method $path $(jq -c . <<< "$input")" >> "$GH_WRITES"
STUB
chmod +x "$tmp/bin/gh"

# answers <folder>: what GitHub answers from now on, a copy that a test may change
answers() {
    rm -rf "$tmp/answers" "$tmp/writes"
    cp -r "$recorded/$1" "$tmp/answers"
    : > "$tmp/writes"
}

github_settings() { # github_settings [args...]: just github-settings among the stand-ins
    env PATH="$tmp/bin:$PATH" GH_ANSWERS="$tmp/answers" GH_WRITES="$tmp/writes" \
        just --justfile "$skali/justfile" github-settings "$@"
}

no_writes() {
    [[ ! -s "$tmp/writes" ]] || { echo "written:"; cat "$tmp/writes"; return 1; }
}

equal_settings_end_without_error() {
    answers equal
    github_settings && no_writes
}
check "github-settings ends without error when nothing differs, and only reads" equal_settings_end_without_error

# change <answer> <jq filter>: GitHub answers otherwise than recorded
change() {
    jq "$2" "$tmp/answers/$1.json" > "$tmp/changed"
    mv "$tmp/changed" "$tmp/answers/$1.json"
}

# names <line...>: comparing fails, prints each of those lines and writes nothing
names() {
    local line status=0
    github_settings > "$tmp/compared" 2>&1 || status=$?
    cat "$tmp/compared"
    [[ $status -ne 0 ]] || { echo "the command succeeded"; return 1; }
    for line in "$@"; do
        grep -qxF -- "yanctab/skali: $line" "$tmp/compared" || { echo "no line: $line"; return 1; }
    done
    no_writes
}

a_changed_setting_is_named() {
    answers equal
    change skali '.allow_merge_commit = true'
    names 'repository.allow_merge_commit: wanted false, live true' &&
        [[ "$(grep -c '^yanctab/skali: ' "$tmp/compared")" == 1 ]]
}
check "a changed setting is named with its wanted and live value, and nothing is written" a_changed_setting_is_named

a_changed_ruleset_is_named() {
    answers equal
    change skali_rulesets_1 '.bypass_actors = [{actor_id: 5, actor_type: "RepositoryRole", bypass_mode: "always"}]
        | .rules |= map(select(.type != "non_fast_forward"))'
    names 'ruleset "main": bypass_actors: wanted [], live [{"actor_id":5,"actor_type":"RepositoryRole","bypass_mode":"always"}]' \
        'ruleset "main": rules: wanted ["deletion","non_fast_forward","pull_request","required_linear_history","required_status_checks"], live ["deletion","pull_request","required_linear_history","required_status_checks"]'
}
check "a changed rule or bypass of a ruleset is named" a_changed_ruleset_is_named

a_ruleset_the_file_does_not_have_is_named() {
    answers equal
    change skali_rulesets '. + [{id: 3, name: "ProtectMain", target: "branch", source_type: "Repository", enforcement: "disabled"}]'
    names 'ruleset "ProtectMain" (branch, disabled): live, but not in the file'
}
check "a live ruleset that the file does not have is named" a_ruleset_the_file_does_not_have_is_named

if [[ $failed -ne 0 ]]; then
    exit 1
fi
