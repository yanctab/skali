#!/usr/bin/env bash
# Installs the Claude Code plugins the repo enables, for this project.
#
# The list is `enabledPlugins` in the repo's .claude/settings.json: every
# plugin set to true is installed, after its marketplace is added when
# Claude Code does not know it yet. Safe to run again.
source "$(dirname "$0")/lib.sh"

settings="$REPO_DIR/.claude/settings.json"
if [[ ! -f "$settings" ]]; then
    echo "no .claude/settings.json: no plugins to install"
    exit 0
fi
command -v claude > /dev/null 2>&1 || die "claude (Claude Code) is not installed; install it, then run 'just setup' again"

# Where a marketplace comes from. A plugin from another marketplace needs
# a line here.
marketplace_source() {
    case "$1" in
        claude-plugins-official) echo "anthropics/claude-plugins-official" ;;
        yanctab-marketplace) echo "yanctab/yanctab-claude-marketplace" ;;
        *) return 1 ;;
    esac
}

known="$(claude plugin marketplace list 2> /dev/null || true)"
mapfile -t plugins < <(jq -r '.enabledPlugins // {} | to_entries[] | select(.value == true) | .key' "$settings" | sort)

for plugin in "${plugins[@]}"; do
    marketplace="${plugin#*@}"
    [[ "$marketplace" != "$plugin" ]] || die "plugin '$plugin' in $settings must be written as <plugin>@<marketplace>"
    if ! grep -qw -- "$marketplace" <<< "$known"; then
        source="$(marketplace_source "$marketplace")" ||
            die "plugin '$plugin': no source known for the marketplace '$marketplace'; add it to scripts/plugins.sh"
        claude plugin marketplace add "$source"
        known+=$'\n'"$marketplace"
    fi
    claude plugin install "$plugin" --scope project
done

echo "Claude Code plugins installed: ${plugins[*]:-none}"
