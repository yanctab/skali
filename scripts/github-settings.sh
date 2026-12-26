#!/usr/bin/env bash
# Compares a repo's GitHub settings with .github/settings.json and names each difference. Run by the
# maintainer, with their own gh login as an admin; never in CI. It sources no other file, so that
# what runs with that login is this file and the settings.
#
#   github-settings.sh [repo]    without a repo: skali
set -euo pipefail

die() {
    echo "github-settings: $*" >&2
    exit 1
}

settings="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/.github/settings.json"
repo="${1:-skali}"
for tool in gh jq; do
    command -v "$tool" > /dev/null || die "$tool is not installed: run 'just setup'"
done

# What the file wants for the repo: the shared part, with what differs between repos filled in
wanted="$(jq --arg repo "$repo" '
    .repos[$repo] as $entry | .shared as $shared
    | $shared.settings
    | .selected_actions.patterns_allowed = $entry.actions
    | .workflow.can_approve_pull_request_reviews = $entry.can_create_pull_requests
    | {settings: ., rulesets: [$shared.rulesets[]
        | if $entry.ci_check != null and .name == $shared.ci_check_rule.ruleset then
            .rules += [{type: "required_status_checks", parameters: ($shared.ci_check_rule.parameters
                + {required_status_checks: [{context: $entry.ci_check,
                    integration_id: $shared.ci_check_rule.integration_id}]})}]
          else . end]}
' "$settings")"
owner="$(jq -r .owner "$settings")"
full="$owner/$repo"
api="repos/$full"

# The API path of each group of settings
declare -A path=(
    [repository]="$api"
    [actions]="$api/actions/permissions"
    [selected_actions]="$api/actions/permissions/selected-actions"
    [workflow]="$api/actions/permissions/workflow"
    [fork_pr_approval]="$api/actions/permissions/fork-pr-contributor-approval"
    [immutable_releases]="$api/immutable-releases"
)
# in the order they can be set in
groups=(repository actions selected_actions workflow fork_pr_approval immutable_releases)

errors="$(mktemp)"
trap 'rm -f "$errors"' EXIT

# get <path> [flag...]: GitHub's answer; on a refusal, fails with GitHub's message in $errors
get() {
    gh api "$@" 2> "$errors"
}

# Values of a ruleset by name, so that they compare and print one at a time
flatten='
    def sorted: if type == "array" then sort else . end;
    [ {target, enforcement, bypass_actors},
      (.conditions.ref_name // {} | {include, exclude}),
      {rules: (.rules // [] | map(.type))},
      (.rules // [] | .[] | .type as $type | .parameters // {} | with_entries(.key = "\($type).\(.key)"))
    ] | add | with_entries(select(.value != null) | .value |= sorted)'

# differences <label> <wanted object> <live object>: a line for each wanted value that the live
# object does not have, or has another of
differences() {
    jq -rn --arg label "$1" --argjson wanted "$2" --argjson live "$3" '
        def sorted: if type == "array" then sort else . end;
        $wanted | to_entries[] | .key as $key | (.value | sorted) as $value
        | if $live | has($key) | not then
            "\($label)\($key): cannot be read, so it is not known to be \($value | tojson)"
          elif ($live[$key] | sorted) != $value then
            "\($label)\($key): wanted \($value | tojson), live \($live[$key] | tojson)"
          else empty end'
}

compare_settings() {
    local group live
    for group in "${groups[@]}"; do
        if ! live="$(get "${path[$group]}")"; then
            echo "$group: cannot be read: $(cat "$errors")"
            continue
        fi
        differences "$group." "$(jq -c ".settings.$group" <<< "$wanted")" "$live"
    done
}

compare_rulesets() {
    local list name id live ruleset
    if ! list="$(get "$api/rulesets?per_page=100" --paginate)"; then
        echo "rulesets: cannot be read: $(cat "$errors")"
        return
    fi
    list="$(jq -cs 'add // []' <<< "$list")"
    while read -r ruleset; do
        name="$(jq -r .name <<< "$ruleset")"
        id="$(jq -r --arg name "$name" '.[] | select(.name == $name and .source_type == "Repository") | .id' <<< "$list")"
        if [[ -z "$id" ]]; then
            echo "ruleset \"$name\": wanted, live it is missing"
        elif ! live="$(get "$api/rulesets/$id")"; then
            echo "ruleset \"$name\": cannot be read: $(cat "$errors")"
        else
            differences "ruleset \"$name\": " "$(jq -c "$flatten" <<< "$ruleset")" "$(jq -c "$flatten" <<< "$live")"
        fi
    done < <(jq -c '.rulesets[]' <<< "$wanted")
    # the rest, the organization's included
    jq -r --argjson wanted "$wanted" '.[]
        | select(.source_type != "Repository" or (.name as $name | $wanted.rulesets | map(.name) | index($name) | not))
        | "ruleset \"\(.name)\" (\(.target), \(.enforcement)): live, but not in the file"' <<< "$list"
}

# compare: prints what differs or cannot be read, and succeeds when there is nothing
compare() {
    local found
    found="$(compare_settings; compare_rulesets)"
    if [[ -z "$found" ]]; then
        echo "$full: GitHub has what the file says"
        return 0
    fi
    sed "s|^|$full: |" <<< "$found"
    return 1
}

compare
