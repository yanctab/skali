# Where the work on this repo is: on GitHub, or on the Gitea of skali-factory on
# this machine. .skali.json says which; then GitHub only has what is released:
#
#   {"service": "gitea", "releases": "https://github.com/<owner>/<repo>"}
#
# Sourced after lib.sh, not run.

work_is_on_gitea() {
    local service
    [[ -f "$REPO_DIR/.skali.json" ]] || return 1
    service="$(jq -r '.service // empty' "$REPO_DIR/.skali.json")" || die ".skali.json cannot be read"
    [[ "$service" == gitea ]]
}

# The address of the repo that has the releases, for a repo on Gitea
releases_url() {
    local url
    url="$(jq -r '.releases // empty' "$REPO_DIR/.skali.json")"
    [[ "$url" == https://* ]] || die '.skali.json lacks "releases", the https address of the repo with the releases'
    echo "${url%.git}.git"
}

# <project>/<repo> on Gitea, from the remote
gitea_repo() {
    local url
    url="$(git -C "$REPO_DIR" remote get-url origin)" || die "this repo has no remote 'origin'"
    url="${url%.git}"
    [[ "$url" =~ [/:]([^/:]+/[^/:]+)$ ]] || die "the remote 'origin' names no repo"
    echo "${BASH_REMATCH[1]}"
}

# Gitea's API, with the login that `just dev` of skali-factory made
gitea_api() {
    GITEA_CLI_CONFIG_DIR="${GITEA_CLI_CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/skali-factory/gt}" gt api "$@"
}

# gitea_pulls <branch>: its pull requests, open or not, in the form gh gives
gitea_pulls() {
    gitea_api "repos/$(gitea_repo)/pulls?state=all&sort=recentupdate&limit=50" --paginate --slurp |
        jq --arg branch "$1" '[add // [] | .[] | select(.head.label == $branch) | {number, title, body,
            state: (if .merged then "MERGED" else .state | ascii_upcase end), url: .html_url, headRefOid: .head.sha}]'
}

# --- Gitea as the cluster sees it ---

# Gitea listens on this machine only. In the cluster's network it has this name,
# and Argo CD logs in over SSH with a key that can only read this repo.
gitea_name=skali-gitea
gitea_address() {
    echo "ssh://git@$gitea_name:2222/$(gitea_repo).git"
}

gitea_container() {
    docker ps --quiet --filter label=com.docker.compose.project=skali-factory \
        --filter label=com.docker.compose.service=gitea
}

# Puts Gitea in the cluster's network. Again each time: a new container of Gitea
# is not in it.
connect_gitea() {
    local container
    container="$(gitea_container)"
    [[ -n "$container" ]] || die "Gitea does not run: run 'just dev' in skali-factory"
    docker inspect "$container" | jq -e --arg network "k3d-$SKALI_CLUSTER" \
        '.[0].NetworkSettings.Networks | has($network)' > /dev/null && return
    docker network connect --alias "$gitea_name" "k3d-$SKALI_CLUSTER" "$container"
}

# Takes it out again, so that the network can be removed with the cluster
disconnect_gitea() {
    local container
    container="$(gitea_container)"
    [[ -z "$container" ]] ||
        docker network disconnect "k3d-$SKALI_CLUSTER" "$container" 2> /dev/null || true
}

# The folder with the key, which skali-factory makes
gitea_key_folder() {
    local repo folder
    repo="$(gitea_repo)"
    folder="${XDG_CONFIG_HOME:-$HOME/.config}/skali-factory/read-keys/${repo/\//-}"
    [[ -f "$folder/key" && -f "$folder/known_hosts" ]] ||
        die "Argo CD has no key to read $repo on Gitea: run 'just read-key ${repo/\// }' in skali-factory"
    echo "$folder"
}
