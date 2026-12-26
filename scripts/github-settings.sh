#!/usr/bin/env bash
# Compares a repo's GitHub settings with .github/settings.json and names each difference. Run by the
# maintainer, with their own gh login as an admin; never in CI. It sources no other file, so that
# what runs with that login is this file and the settings.
#
#   github-settings.sh [repo] [--apply]    without a repo: skali
#
# Without --apply it only reads. With it, what differs is set, and the settings are compared again.
set -euo pipefail

die() {
    echo "github-settings: $*" >&2
    exit 1
}

settings="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/.github/settings.json"
repo="" apply=""
for arg in "$@"; do
    case "$arg" in
        --apply) apply=1 ;;
        -*) die "unknown flag '$arg' (the only one is --apply)" ;;
        *)
            [[ -z "$repo" ]] || die "one repo at a time"
            repo="$arg"
            ;;
    esac
done
repo="${repo:-skali}"
for tool in gh jq; do
    command -v "$tool" > /dev/null || die "$tool is not installed: run 'just setup'"
done

jq -e --arg repo "$repo" '.repos | has($repo)' "$settings" > /dev/null ||
    die "no entry for '$repo' in $settings (it has: $(jq -r '.repos | keys | join(", ")' "$settings"))"
# an entry that lacks one of these would want less than is meant
jq -e --arg repo "$repo" '.repos[$repo] | has("ci_check") and (.actions | type == "array")
    and (.can_create_pull_requests | type == "boolean")' "$settings" > /dev/null ||
    die "the entry for '$repo' in $settings needs ci_check, actions and can_create_pull_requests"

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

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
errors="$work/errors"
# the writes that would make GitHub match, one JSON object each, filled while comparing
plan="$work/plan"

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

# planned <label> <method> <path> <body> <setting>...: a write that --apply makes
planned() {
    local label="$1" method="$2" at="$3" body="$4"
    shift 4
    jq -cn --arg label "$label" --arg method "$method" --arg path "$at" --argjson body "$body" \
        '{$label, $method, $path, $body, settings: $ARGS.positional}' --args "$@" >> "$plan"
}

compare_settings() {
    local group want live found method body changed
    for group in "${groups[@]}"; do
        want="$(jq -c ".settings.$group" <<< "$wanted")"
        if ! live="$(get "${path[$group]}")"; then
            # GitHub has no list of allowed actions to show while every action is allowed
            if [[ "$group" == selected_actions ]] &&
                live="$(get "${path[actions]}")" && [[ "$(jq -r .allowed_actions <<< "$live")" != selected ]]; then
                live="$(jq -c 'map_values("not in force, as not only listed actions are allowed")' <<< "$want")"
            else
                echo "$group: cannot be read: $(cat "$errors")"
                continue
            fi
        fi
        found="$(differences "$group." "$want" "$live")"
        [[ -z "$found" ]] || echo "$found"
        # only what was read is written, so that nothing is changed unseen
        body="$(jq -cn --argjson want "$want" --argjson live "$live" \
            '$want | with_entries(select(.key as $key | $live | has($key)))')"
        mapfile -t changed < <(jq -rn --arg group "$group" --argjson body "$body" --argjson live "$live" '
            def sorted: if type == "array" then sort else . end;
            $body | to_entries[] | select((.value | sorted) != ($live[.key] | sorted))
            | "\($group).\(.key): \(.value | tojson)"')
        [[ ${#changed[@]} -gt 0 ]] || continue
        method=PUT
        case "$group" in
            repository) method=PATCH ;;
            immutable_releases)
                [[ "$(jq .enabled <<< "$body")" == true ]] || method=DELETE
                body=null
                ;;
        esac
        planned "$group" "$method" "${path[$group]}" "$body" "${changed[@]}"
    done
}

compare_rulesets() {
    local list name id live ruleset found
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
            planned "ruleset \"$name\"" POST "$api/rulesets" "$ruleset" "ruleset \"$name\": new"
        elif ! live="$(get "$api/rulesets/$id")"; then
            echo "ruleset \"$name\": cannot be read: $(cat "$errors")"
        else
            found="$(differences "ruleset \"$name\": " "$(jq -c "$flatten" <<< "$ruleset")" "$(jq -c "$flatten" <<< "$live")")"
            [[ -n "$found" ]] || continue
            echo "$found"
            planned "ruleset \"$name\"" PUT "$api/rulesets/$id" "$ruleset" "ruleset \"$name\": as the file has it"
        fi
    done < <(jq -c '.rulesets[]' <<< "$wanted")
    # the rest, the organization's included
    jq -r --argjson wanted "$wanted" '.[]
        | select(.source_type != "Repository" or (.name as $name | $wanted.rulesets | map(.name) | index($name) | not))
        | "ruleset \"\(.name)\" (\(.target), \(.enforcement)): live, but not in the file"' <<< "$list"
}

# Makes the planned writes; fails when GitHub refuses one
apply_plan() {
    local write method at body label refused=0
    while read -r -u 3 write; do
        jq -r --arg full "$full" '.settings[] | "\($full): setting \(.)"' <<< "$write"
        method="$(jq -r .method <<< "$write")"
        at="$(jq -r .path <<< "$write")"
        body="$(jq -c .body <<< "$write")"
        label="$(jq -r .label <<< "$write")"
        if [[ "$body" == null ]]; then
            gh api --method "$method" "$at" > /dev/null 2> "$errors"
        else
            gh api --method "$method" "$at" --input - <<< "$body" > /dev/null 2> "$errors"
        fi || {
            echo "$full: $label: could not be set: $(cat "$errors")"
            refused=1
        }
    done 3< "$plan"
    return $refused
}

# Prints what differs or cannot be read, and sets differs=1 when there is any such line. Never call
# it as a condition: bash then carries on past a failed command, which could read as equal.
differs=0
compare() {
    : > "$plan"
    (
        compare_settings
        compare_rulesets
    ) > "$work/found"
    if [[ -s "$work/found" ]]; then
        differs=1
        sed "s|^|$full: |" "$work/found"
    else
        differs=0
        echo "$full: GitHub has what the file says"
    fi
}

compare
if [[ -z "$apply" || $differs -eq 0 ]]; then
    exit $differs
fi
refused=0
apply_plan || refused=1
echo "$full: comparing again"
compare
exit $((differs | refused))
