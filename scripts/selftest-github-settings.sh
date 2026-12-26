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
body="$(jq -c . <<< "${input:-null}")"
echo "$method $path $body" >> "$GH_WRITES"
if [[ -e "$file.refused" ]]; then
    echo "gh: $(cat "$file.refused")" >&2
    exit 1
fi
rm -f "$file.error"
if [[ "$method" == POST ]]; then
    id=$(($(jq 'map(.id) | max // 0' "$file.json") + 1))
    jq --argjson id "$id" '. + {id: $id, source_type: "Repository"}' <<< "$body" > "${file}_$id.json"
    jq --slurpfile new "${file}_$id.json" '. + $new' "$file.json" > "$file.new"
elif [[ "$path" == */immutable-releases ]]; then
    echo '{"enabled": true}' > "$file.new"
else
    jq --argjson body "$body" '. + $body' <(cat "$file.json" 2> /dev/null || echo '{}') > "$file.new"
fi
mv "$file.new" "$file.json"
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

# The answers of today, when nothing has been set yet, recorded from GitHub
apply() {
    github_settings --apply > "$tmp/applied" 2>&1
    local status=$?
    cat "$tmp/applied" "$tmp/writes"
    return $status
}

# written <method> <path> <jq filter>: one such write was made, with a body the filter accepts
written() {
    local bodies
    bodies="$(grep -- "^$1 repos/yanctab/$2 " "$tmp/writes" | cut -d' ' -f3-)"
    jq -es "length == 1 and (.[0] | $3)" <<< "$bodies" > /dev/null || { echo "not written as expected: $1 $2"; return 1; }
}

apply_sets_what_differs_and_compares_again() {
    answers unprotected
    apply || return 1
    written PATCH skali '.allow_squash_merge and (.allow_merge_commit | not) and .delete_branch_on_merge' &&
        written PUT skali/actions/permissions '.allowed_actions == "selected" and .sha_pinning_required' &&
        written PUT skali/actions/permissions/selected-actions '(.patterns_allowed | length) == 6' &&
        written PUT skali/actions/permissions/fork-pr-contributor-approval '.approval_policy == "all_external_contributors"' &&
        written PUT skali/immutable-releases '. == null' &&
        [[ "$(grep -c '^POST repos/yanctab/skali/rulesets ' "$tmp/writes")" == 2 ]] &&
        grep -qxF 'yanctab/skali: GitHub has what the file says' "$tmp/applied"
}
check "--apply sets what differs, then compares again and finds nothing" apply_sets_what_differs_and_compares_again

# it is in the same setting as the default access, so it is never changed unsaid
apply_names_the_right_to_open_pull_requests() {
    answers unprotected
    change skali_actions_permissions_workflow '.can_approve_pull_request_reviews = true'
    apply || return 1
    grep -qF 'setting workflow.can_approve_pull_request_reviews: false' "$tmp/applied" &&
        written PUT skali/actions/permissions/workflow '.can_approve_pull_request_reviews == false'
}
check "--apply names it when it changes whether Actions may create pull requests" apply_names_the_right_to_open_pull_requests

apply_changes_only_what_differs() {
    answers equal
    change skali_rulesets_2 '.enforcement = "disabled"'
    change skali '.delete_branch_on_merge = false'
    apply || return 1
    [[ "$(cut -d' ' -f1,2 "$tmp/writes" | paste -sd,)" == "PATCH repos/yanctab/skali,PUT repos/yanctab/skali/rulesets/2" ]]
}
check "--apply writes only the groups and rulesets that differ" apply_changes_only_what_differs

what_cannot_be_read_is_said() {
    answers equal
    echo 'Resource not accessible (HTTP 403)' > "$tmp/answers/skali_actions_permissions_workflow.error"
    # an account that is not an admin gets an answer with less in it
    change skali 'del(.delete_branch_on_merge)'
    change skali_rulesets_1 'del(.bypass_actors)'
    names 'workflow: cannot be read: gh: Resource not accessible (HTTP 403)' \
        'repository.delete_branch_on_merge: cannot be read, so it is not known to be true' \
        'ruleset "main": bypass_actors: cannot be read, so it is not known to be []'
}
check "what cannot be read is said, and is never counted as equal" what_cannot_be_read_is_said

an_answer_that_cannot_be_understood_is_not_equal() {
    answers equal
    echo '<html>' > "$tmp/answers/skali_actions_permissions.json"
    ! github_settings > "$tmp/compared" 2>&1 && ! grep -q 'has what the file says' "$tmp/compared" && no_writes
}
check "an answer that cannot be understood is an error, not equal" an_answer_that_cannot_be_understood_is_not_equal

what_cannot_be_set_is_said() {
    answers unprotected
    echo 'Upgrade your plan (HTTP 422)' > "$tmp/answers/skali_immutable-releases.refused"
    ! apply && grep -qxF 'yanctab/skali: immutable_releases: could not be set: gh: Upgrade your plan (HTTP 422)' "$tmp/applied" &&
        # the rest is set all the same
        [[ "$(grep -c '^POST repos/yanctab/skali/rulesets ' "$tmp/writes")" == 2 ]]
}
check "what cannot be set is said, and the recipe ends with an error" what_cannot_be_set_is_said

# every repo, against the answers of one where nothing is set
each_repo_has_an_entry() {
    local repo file checks
    for repo in skali skali-claude-plugin ywflow-claude-plugin yanctab-claude-marketplace; do
        answers unprotected
        for file in "$tmp/answers"/skali*; do
            [[ "$repo" == skali ]] || mv "$file" "${file/answers\/skali/answers\/$repo}"
        done
        github_settings "$repo" --apply > "$tmp/applied" 2>&1 || { cat "$tmp/applied"; return 1; }
        checks="$(grep -- "^POST repos/yanctab/$repo/rulesets " "$tmp/writes" | cut -d' ' -f3- |
            jq -r '.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[]
                | "\(.context) \(.integration_id)"')"
        case "$repo" in
            skali) [[ "$checks" == "check 15368" ]] ;;
            yanctab-claude-marketplace) [[ -z "$checks" ]] ;;
            *) [[ "$checks" == "validate 15368" ]] ;;
        esac || { echo "$repo requires: $checks"; return 1; }
    done
}
check "each of the four repos has its entry, with its CI check, the marketplace none" each_repo_has_an_entry

a_repo_without_an_entry_is_refused() {
    answers equal
    ! github_settings elsewhere > "$tmp/compared" 2>&1 && grep -q "no entry for 'elsewhere'" "$tmp/compared" && no_writes ||
        { cat "$tmp/compared"; return 1; }
}
check "a repo without an entry is refused" a_repo_without_an_entry_is_refused

a_variant_repo_does_not_get_it() {
    mkdir -p "$tmp/variant"
    printf "import '%s/skali.just'\n" "$skali" > "$tmp/variant/justfile"
    just --justfile "$tmp/variant/justfile" --summary > "$tmp/summary" || return 1
    ! tr ' ' '\n' < "$tmp/summary" | grep -qx github-settings &&
        just --justfile "$skali/justfile" --summary | tr ' ' '\n' | grep -x github-settings > /dev/null
}
check "a variant repo does not get github-settings" a_variant_repo_does_not_get_it

if [[ $failed -ne 0 ]]; then
    exit 1
fi
