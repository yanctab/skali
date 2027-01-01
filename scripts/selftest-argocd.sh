#!/usr/bin/env bash
# Tests `just try`, `just argocd-up` and what `just cluster-up` leaves to Argo CD,
# with a copy of skali as a repo of its own and a local remote. docker, gh, k3d,
# kubectl, helm and curl are stand-ins (system boundaries), so no cluster is
# needed; git is real. Part of `just selftest`.
set -euo pipefail

skali="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unset SKALI_DIR REPO_DIR INVOCATION_DIR
export GIT_AUTHOR_NAME=Ann GIT_AUTHOR_EMAIL=ann@club.example
export GIT_COMMITTER_NAME=Ann GIT_COMMITTER_EMAIL=ann@club.example GIT_CONFIG_GLOBAL=/dev/null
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

repo="$tmp/repo" origin="$tmp/club/skali.git" state="$tmp/state" data="$tmp/data"
folder="$data/skali/test"
pulls="$tmp/pulls"
mkdir -p "$repo/variants" "$repo/deploy" "$state" "$pulls" "$tmp/bin" "$data"
cp -r "$skali/skali.just" "$skali/justfile" "$skali/scripts" "$repo/"
cp -r "$skali/deploy/chart" "$skali/deploy/cluster" "$skali/deploy/images" "$repo/deploy/"
cp -r "$skali/examples" "$repo/"
if [[ -d "$skali/deploy/production" ]]; then cp -r "$skali/deploy/production" "$repo/deploy/"; fi
# the club has released nothing yet, whatever skali's own main has; a check that
# needs a version file commits one itself
rm -f "$repo/deploy/production/version.yaml"
cp "$skali/.gitignore" "$repo/"
printf '{"tiles": []}\n' > "$repo/variants/demo.json"
printf '{"tiles": []}\n' > "$repo/variants/club.json"
git init -q -b main "$repo"
git -C "$repo" add -A
git -C "$repo" commit -qm "a club's skali"
git clone -q --bare "$repo" "$origin"
# the remote is reached over ssh, as a developer's is; this stand-in for ssh
# runs what git asks for in the folder that holds it
printf '#!/usr/bin/env bash\ncommand="${!#}"\ncd "%s" && eval "${command/ \\'"'"'\\// \\'"'"'}"\n' "$tmp" > "$tmp/bin/ssh"
chmod +x "$tmp/bin/ssh"
export GIT_SSH_COMMAND="$tmp/bin/ssh" GIT_SSH_VARIANT=simple
git -C "$repo" remote add origin git@code.example:club/skali.git
# the working copy is on a branch of its own, with work that is not committed
git -C "$repo" checkout -qb feat/own-work
echo unfinished > "$repo/unfinished"

# A new commit on the remote's main, made in a clone of its own
newer_main() {
    git clone -q "$origin" "$tmp/other"
    date +%s%N > "$tmp/other/newer"
    git -C "$tmp/other" add newer
    git -C "$tmp/other" commit -qm newer
    git -C "$origin" fetch -q "$tmp/other" main:main
    rm -rf "$tmp/other"
}

# every call is logged in $STATE/calls; a file $STATE/fail-<what> makes it fail
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
echo "docker $*" >> "$STATE/calls"
# $STATE/start-says is what docker writes when the storage's container cannot start
if [[ "$1" == start && -e "$STATE/start-says" ]]; then
    cat "$STATE/start-says" >&2
    exit 1
fi
# the storage of the backups: its container, which $STATE/storage says is running
# or stopped, else there is none
if [[ "$*" == "ps "*skali-backup-storage* ]]; then
    [[ ! -e "$STATE/storage" ]] || [[ "$2" != *a* && "$(cat "$STATE/storage")" != running ]] || echo 0123abc
    exit 0
fi
# the git server of a rehearsal, and its address in the cluster's network
if [[ "$*" == "inspect skali-rehearsal-cluster-git" ]]; then
    echo '[{"NetworkSettings":{"Networks":{"k3d-skali-rehearsal":{"IPAddress":"172.30.0.2"}}}}]'
    exit 0
fi
# Gitea's container, and the networks it is in
case "$1 ${2:-}" in
    "ps "*) [[ -e "$STATE/no-gitea" ]] || echo gitea-1; exit 0 ;;
    "inspect gitea-1")
        if [[ -e "$STATE/connected" ]]; then network='"k3d-skali": {}'; else network='"factory": {}'; fi
        echo "[{\"NetworkSettings\": {\"Networks\": {$network}}}]"
        exit 0
        ;;
    "network connect") touch "$STATE/connected"; exit 0 ;;
    "network disconnect") rm -f "$STATE/connected"; exit 0 ;;
esac
# the storage of the backups: its volume, and whether it has any under a name
if [[ "$1 ${2:-}" == "volume ls" ]]; then
    [[ ! -e "$STATE/backed-up" ]] || echo skali-backup-storage
    exit 0
fi
if [[ "$*" == "run --rm -v skali-backup-storage:"* ]]; then
    [[ "$*" != *"/skali-backups/$(cat "$STATE/backed-up")/"* ]] || echo /data/found/xl.meta
    exit 0
fi
# `docker run <image> describe --json`; docker also writes warnings to stderr
if [[ "$1" == run ]]; then
    echo "WARNING: the requested image's platform may not match" >&2
    echo '{"migrations":[{"version":1,"checksum":"aaa"}],
        "modules":[{"id":"calendar","migrations":[{"version":1,"checksum":"bbb"}]}]}'
    exit 0
fi
[[ "$1" == build ]] || exit 0
[[ ! -e "$STATE/fail-build" ]] || exit 1
# a Dockerfile on stdin, with no repo to build from
[[ "${!#}" != - ]] || { cat > /dev/null; exit 0; }
while [[ $# -gt 0 ]]; do
    [[ "$1" == --iidfile ]] && iid="$2"
    [[ "$1" == --target ]] && target="$2"
    last="$1"
    shift
done
# the image's id follows what is built
printf 'sha256:%s' "$({ echo "$target"; git -C "$last" rev-parse HEAD; } | sha256sum | cut -d ' ' -f 1)" > "$iid"
STUB
# answers `gh pr view <number>` from $PULLS/<number>.json
cat > "$tmp/bin/gh" << 'STUB'
#!/usr/bin/env bash
echo "gh $*" >> "$STATE/calls"
# gh also writes hints to stderr when all is well
echo "hint: there is another way to wait for this pull request" >&2
cat "$PULLS/$3.json" 2> /dev/null && exit 0
echo "GraphQL: Could not resolve to a PullRequest with the number of $3. (repository.pullRequest)" >&2
exit 1
STUB
cat > "$tmp/bin/k3d" << 'STUB'
#!/usr/bin/env bash
echo "k3d $*" >> "$STATE/calls"
case "$1 $2" in
    "cluster list") echo '[{"name":"skali","serversRunning":1}]' ;;
    "cluster create") [[ ! -e "$STATE/fail-create" ]] || exit 1 ;;
    "image import")
        [[ ! -e "$STATE/fail-import" ]] || exit 1
        git -C "$ORIGIN" rev-parse -q --verify refs/heads/test > "$STATE/test-at-import" || true
        ;;
esac
STUB
cat > "$tmp/bin/helm" << 'STUB'
#!/usr/bin/env bash
echo "helm $*" >> "$STATE/calls"
if [[ "$1" == template && -e "$STATE/backups" && "$*" != *--show-only* ]]; then
    printf 'kind: ScheduledBackup\nmetadata:\n  name: database\n'
fi
case "$*" in
    "template skali-demo-production "*) echo '    - host: "skali-demo-production.localhost"' ;;
    template*) echo '    - host: "skali-demo.localhost"' ;;
    *argo-cd*) touch "$STATE/argocd" ;;
esac
STUB
cat > "$tmp/bin/kubectl" << 'STUB'
#!/usr/bin/env bash
echo "kubectl $*" >> "$STATE/calls"
# as the real one, which keeps what it learns about a cluster there
[[ -z "${KUBECACHEDIR:-}" ]] || mkdir -p "$KUBECACHEDIR"
all="$*" words=() file=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --kubeconfig | -n | -o | -l) shift ;;
        --) break ;;
        -f) file="$2" && shift ;;
        -*) ;;
        *) words+=("$1") ;;
    esac
    shift
done
case "${words[0]}" in
    # psql in the database's pod; $STATE/history is what the database has
    exec)
        echo "Defaulted container \"postgres\" out of: postgres" >&2
        if [[ "$all" == *to_regclass* ]]; then
            echo skali.migration_history
        else
            cat "$STATE/history"
        fi
        ;;
    delete)
        # Argo CD makes a deleted database again, empty
        [[ "${words[1]}" != cluster.postgresql.cnpg.io ]] || { rm -f "$STATE/history" && touch "$STATE/history"; }
        ;;
    rollout) [[ ! -e "$STATE/fail-rollout" || "${words[2]}" != deployment/api ]] || exit 1 ;;
    apply)
        manifest="$(if [[ "$file" == - ]]; then cat; else cat "$file"; fi)"
        if grep -q '^kind: Application$' <<< "$manifest"; then
            echo "applied Application" >> "$STATE/calls"
            printf '%s\n' "$manifest" > "$STATE/application.yaml"
            git -C "$ORIGIN" rev-parse -q --verify refs/heads/test > "$STATE/test-at-apply" || true
        fi
        if grep -q '^kind: AppProject$' <<< "$manifest" && grep -q 'name: skali-test$' <<< "$manifest"; then
            printf '%s\n' "$manifest" > "$STATE/project.yaml"
        fi
        if [[ "$(jq -r .kind <<< "$manifest" 2> /dev/null)" == Secret ]]; then
            printf '%s\n' "$manifest" > "$STATE/key.json"
        fi
        if grep -q '^kind: ApplicationSet$' <<< "$manifest"; then
            printf '%s\n' "$manifest" > "$STATE/production.yaml"
        fi
        ;;
    get)
        case "${words[1]}" in
            crd) [[ ! -e "$STATE/argocd" ]] || echo "customresourcedefinition/${words[2]}" ;;
            application*)
                [[ -e "$STATE/application.yaml" && "${words[2]}" == skali-demo ]] || exit 0
                if [[ "$all" != *"-o json"* ]]; then
                    echo application.argoproj.io/skali-demo
                    exit 0
                fi
                revision="$(git -C "$ORIGIN" rev-parse refs/heads/test)"
                # Argo CD takes a moment to see a new commit
                if [[ -e "$STATE/stale" ]]; then
                    revision=0000 && rm "$STATE/stale"
                fi
                echo "answered $revision" >> "$STATE/calls"
                printf '{"spec":{"source":{"repoURL":"%s"}},"status":{"sync":{"status":"Synced","revision":"%s"}}}\n' \
                    "$(sed -n 's/^ *repoURL: "\(.*\)"$/\1/p' "$STATE/application.yaml")" "$revision"
                ;;
            secret) printf 'the-password' | base64 ;;
            namespace) echo namespace/skali-demo ;;
            cluster.postgresql.cnpg.io)
                if [[ -e "$STATE/history" ]]; then echo database-1; fi
                ;;
            *) [[ "$all" != *"-o json"* ]] || echo '{"items":[]}' ;;
        esac
        ;;
esac
STUB
cat > "$tmp/bin/curl" << 'STUB'
#!/usr/bin/env bash
echo "curl $*" >> "$STATE/calls"
case "$*" in
    */api/healthz*) echo '{"status":"ok"}' ;;
    *) echo '<div id="root"></div>' ;;
esac
STUB
chmod +x "$tmp/bin/"*

# fresh [argocd]: a cluster without anything, or one where Argo CD owns the demo
fresh() {
    rm -rf "$state" && mkdir -p "$state"
    if [[ "${1:-}" == argocd ]]; then
        touch "$state/argocd"
        printf 'kind: Application\n    repoURL: "%s"\n' "${2:-https://code.example/club/skali.git}" \
            > "$state/application.yaml"
    fi
}
# cluster_just <recipe args...>: just, in the repo, among the stand-ins
cluster_just() {
    (cd "$repo" && env STATE="$state" ORIGIN="$origin" PULLS="$pulls" XDG_DATA_HOME="$data" PATH="$tmp/bin:$PATH" \
        just "$@") > "$tmp/said" 2>&1
}
said() { cat "$tmp/said"; }
test_tip() { git -C "$origin" rev-parse -q --verify refs/heads/test || echo none; }
# what the working copy has and is on
working_copy() {
    git -C "$repo" status --porcelain --branch
    git -C "$repo" rev-parse HEAD
}

try_needs_argocd() {
    fresh
    ! cluster_just try && grep -q "run 'just argocd-up'" "$tmp/said" && [[ "$(test_tip)" == none ]] ||
        { said; return 1; }
}
check "just try without Argo CD names just argocd-up and pushes nothing" try_needs_argocd

makes_test_main_with_the_images() {
    local main before
    fresh argocd
    main="$(git -C "$origin" rev-parse main)"
    before="$(working_copy)"
    cluster_just try || { said; return 1; }
    [[ "$(git -C "$origin" rev-parse 'test^')" == "$main" && "$(git -C "$origin" rev-parse main)" == "$main" ]] ||
        { echo "test is not main and one commit"; return 1; }
    [[ "$(git -C "$origin" diff --name-only main test)" == examples/demo/test-images.yaml ]] ||
        { git -C "$origin" diff --stat main test; return 1; }
    [[ "$(git -C "$origin" show test:examples/demo/test-images.yaml |
        grep -cE '^  (program: "skali-demo|site: "skali-demo-site):[0-9a-f]{12}"$')" == 2 ]] ||
        { git -C "$origin" show test:examples/demo/test-images.yaml; return 1; }
    [[ "$(working_copy)" == "$before" ]] || { echo "the working copy changed"; return 1; }
}
check "just try makes test the latest main and one commit that names the images, and leaves the working copy" \
    makes_test_main_with_the_images

# the images were loaded when test did not yet exist
loads_before_it_pushes() {
    [[ -e "$state/test-at-import" && ! -s "$state/test-at-import" ]] || { echo "test was pushed first"; return 1; }
}
check "just try loads the images before it pushes test" loads_before_it_pushes

follows_main_from_the_same_folder() {
    fresh argocd
    newer_main
    touch "$state/stale"
    cluster_just try || { said; return 1; }
    [[ "$(git -C "$origin" rev-parse 'test^')" == "$(git -C "$origin" rev-parse main)" ]] ||
        { echo "test does not follow main"; return 1; }
    grep -q -- "--iidfile .* $folder\$" "$state/calls" || { echo "not built in $folder"; cat "$state/calls"; return 1; }
    [[ "$(sed -n 's/^answered //p' "$state/calls" | tail -n 1)" == "$(test_tip)" ]] ||
        { echo "ended before Argo CD had the commit"; grep answered "$state/calls"; return 1; }
    grep -q 'https://skali-demo.localhost' "$tmp/said" || { said; return 1; }
}
check "just try builds in the same folder again and ends when Argo CD has deployed exactly that commit" \
    follows_main_from_the_same_folder

leaves_test_when_it_fails() { # leaves_test_when_it_fails <what>
    local tip
    fresh argocd
    tip="$(test_tip)"
    newer_main
    touch "$state/fail-$1"
    ! cluster_just try && [[ "$(test_tip)" == "$tip" ]] || { said; return 1; }
}
check "just try leaves test as it was when the build fails" leaves_test_when_it_fails build
check "just try leaves test as it was when the images cannot be loaded" leaves_test_when_it_fails import

# whether the last run installed or updated that release with Helm
installed_with_helm() { grep -q "^helm .*upgrade --install $1 " "$state/calls"; }

leaves_argocds_deployment() {
    fresh argocd
    cluster_just cluster-up || { said; return 1; }
    ! installed_with_helm skali-demo && ! grep -q '^docker build' "$state/calls" ||
        { echo "it was built or installed"; cat "$state/calls"; return 1; }
    installed_with_helm cloudnative-pg && installed_with_helm plugin-barman-cloud ||
        { echo "the shared tools were left out"; return 1; }
    grep -q "Argo CD owns skali-demo.*'just try'" "$tmp/said" || { said; return 1; }
}
check "cluster-up leaves a deployment that Argo CD owns alone and names just try" leaves_argocds_deployment

installs_other_deployments() {
    fresh argocd
    mkdir -p "$repo/examples/club"
    printf 'address: skali-club.localhost\n' > "$repo/examples/club/values.yaml"
    cluster_just cluster-up club || { said; return 1; }
    installed_with_helm skali-club || { said; return 1; }
}
check "cluster-up installs any other deployment with Helm, also next to Argo CD" installs_other_deployments

works_without_argocd() {
    fresh
    cluster_just cluster-up || { said; return 1; }
    installed_with_helm skali-demo || { said; return 1; }
}
check "cluster-up without Argo CD installs the demo as before" works_without_argocd

no_empty_database_over_backups_by_helm() {
    fresh
    touch "$state/backups"
    echo skali-demo/database > "$state/backed-up"
    ! cluster_just cluster-up || { said; return 1; }
    ! installed_with_helm skali-demo && ! grep -q '^docker build' "$state/calls" && grep -q 'db-restore demo' "$tmp/said" ||
        { said; return 1; }
}
check "cluster-up makes no empty database over the backups of a lost one" no_empty_database_over_backups_by_helm

# The storage of the backups, whose container can be gone or stopped while its
# volume is kept. The deployments' secrets are encrypted to a key made here
export SOPS_AGE_KEY_FILE="$tmp/age-key.txt"
age-keygen -o "$SOPS_AGE_KEY_FILE" 2> /dev/null
printf 'creation_rules:\n  - path_regex: \\.enc\\.env$\n    age: %s\n' "$(age-keygen -y "$SOPS_AGE_KEY_FILE")" \
    > "$tmp/sops.yaml"
secrets_of() { # secrets_of <folder in the repo>
    mkdir -p "$repo/$1"
    printf 'BACKUP_STORAGE_ACCESS_KEY_ID=club-backups\nBACKUP_STORAGE_SECRET_ACCESS_KEY=not-a-real-secret-4711\n' |
        sops --config "$tmp/sops.yaml" encrypt --filename-override secrets.enc.env --input-type dotenv \
            --output-type dotenv > "$repo/$1/secrets.enc.env"
}
secrets_of examples/demo
secrets_of deploy/production

# with_backups [container: running|stopped]: Argo CD owns the demo, which has
# backups, and the storage's volume is on this machine
with_backups() {
    fresh argocd
    touch "$state/backups" "$state/history"
    echo skali-demo/database > "$state/backed-up"
    [[ -z "${1:-}" ]] || echo "$1" > "$state/storage"
}
made_on_the_kept_volume() {
    grep -q '^docker run -d --name skali-backup-storage .*--restart unless-stopped .*-v skali-backup-storage:/data ' \
        "$state/calls" && ! grep -q '^docker volume \(rm\|create\)' "$state/calls" || { said; cat "$state/calls"; return 1; }
}

cluster_up_makes_a_removed_storage_again() {
    with_backups
    cluster_just cluster-up || { said; return 1; }
    made_on_the_kept_volume
}
check "cluster-up makes a removed backup storage again on the kept volume" cluster_up_makes_a_removed_storage_again

starts_a_stopped_storage() {
    with_backups stopped
    cluster_just cluster-up || { said; return 1; }
    grep -q '^docker update --restart unless-stopped skali-backup-storage$' "$state/calls" &&
        grep -q '^docker start skali-backup-storage$' "$state/calls" &&
        ! grep -q '^docker \(run -d\|rm\) ' "$state/calls" || { said; cat "$state/calls"; return 1; }
}
check "cluster-up starts a stopped backup storage, and has it start by itself from then on" starts_a_stopped_storage

# What Docker writes when the network that a container was on is gone, as
# after `just cluster-down`
remakes_a_storage_without_its_network_quietly() {
    with_backups stopped
    printf '%s\n' 'Error response from daemon: failed to set up container networking: network 3f2a9c not found' \
        'failed to start containers: skali-backup-storage' > "$state/start-says"
    cluster_just cluster-up || { said; return 1; }
    made_on_the_kept_volume && ! grep -qE 'Error response from daemon|failed to start containers' "$tmp/said" ||
        { said; return 1; }
}
check "cluster-up makes a storage whose network is gone again, without Docker's error lines" \
    remakes_a_storage_without_its_network_quietly

shows_why_a_storage_does_not_start() {
    with_backups stopped
    echo 'Error response from daemon: error while mounting volume: input/output error' > "$state/start-says"
    cluster_just cluster-up || { said; return 1; }
    grep -q '^Error response from daemon: error while mounting volume' "$tmp/said" || { said; return 1; }
}
check "cluster-up shows Docker's error when the storage does not start for another reason" \
    shows_why_a_storage_does_not_start

makes_no_storage_without_a_volume() {
    with_backups
    rm "$state/backed-up"
    cluster_just cluster-up || { said; return 1; }
    ! grep -q '^docker run -d ' "$state/calls" || { cat "$state/calls"; return 1; }
}
check "cluster-up makes no backup storage where there never was one" makes_no_storage_without_a_volume

goes_on_without_the_key() {
    with_backups
    mv "$SOPS_AGE_KEY_FILE" "$tmp/key.away"
    local code=0
    cluster_just cluster-up || code=$?
    mv "$tmp/key.away" "$SOPS_AGE_KEY_FILE"
    ((code == 0)) && grep -q "warning: the backup storage is not up.*'just backup-storage-up demo'" "$tmp/said" ||
        { said; return 1; }
}
check "cluster-up that cannot make the backup storage again says how to, and goes on" goes_on_without_the_key

argocd_up_makes_a_removed_storage_again() {
    fresh
    touch "$state/backups"
    echo skali-demo-production/database > "$state/backed-up"
    touch "$state/history"
    cluster_just argocd-up || { said; return 1; }
    made_on_the_kept_volume
}
check "argocd-up makes a removed backup storage again for the rehearsal" argocd_up_makes_a_removed_storage_again

# the line number of the first call that matches
call() { grep -n -m 1 -- "$1" "$state/calls" | cut -d : -f 1; }

takes_over() {
    fresh
    newer_main
    cluster_just argocd-up || { said; return 1; }
    ! grep -qE '^helm .*(uninstall|delete) ' "$state/calls" || { echo "helm uninstall"; return 1; }
    ! installed_with_helm skali-demo || { echo "Helm installed the demo"; return 1; }
    installed_with_helm plugin-barman-cloud || { echo "no backup plugin"; return 1; }
    # test is there, with the images loaded, before Argo CD is told to follow it
    [[ -s "$state/test-at-apply" && "$(cat "$state/test-at-apply")" == "$(test_tip)" &&
        "$(git -C "$origin" rev-parse 'test^')" == "$(git -C "$origin" rev-parse main)" ]] ||
        { echo "Argo CD was given an older test"; cat "$state/calls"; return 1; }
    # over https, which needs no key
    grep -q 'repoURL: "https://code.example/club/skali.git"' "$state/application.yaml" || { cat "$state/application.yaml"; return 1; }
    # Helm's records go only when Argo CD has deployed
    local removed deployed
    removed="$(call 'delete secret -l owner=helm,name=skali-demo')"
    deployed="$(call '^answered')"
    [[ -n "$removed" && -n "$deployed" && "$deployed" -lt "$removed" ]] ||
        { echo "Helm's records"; cat "$state/calls"; return 1; }
    grep -q 'https://argocd.localhost' "$tmp/said" && ! grep -q the-password "$tmp/said" || { said; return 1; }
    [[ "$(cat "$data/skali/argocd-password")" == the-password &&
        "$(stat -c %a "$data/skali/argocd-password")" == 600 ]] || { echo "the password file"; return 1; }
}
check "argocd-up hands the demo to Argo CD without helm uninstall, after test is ready" takes_over

rehearsal_waits() {
    grep -q 'repoURL: "https://code.example/club/skali.git"' "$state/production.yaml" &&
        ! grep -q '@REPO_URL@' "$state/production.yaml" || { echo "no rehearsal was set up"; return 1; }
    grep -q 'create namespace skali-demo-production ' "$state/calls" || { echo "no namespace"; return 1; }
    grep -q 'the rehearsal waits.*deploy/production/version.yaml' "$tmp/said" || { said; return 1; }
}
check "argocd-up sets up the rehearsal, which waits while main has no version file" rehearsal_waits

# Mailpit is there before Argo CD is told about the demo, whose mail goes to it
# with no login; the rehearsal's has none
mails_to_mailpit() {
    local installed told
    installed="$(call ' rollout status deployment/mailpit ')"
    told="$(call '^applied Application')"
    grep -q -- ' apply -f .*/deploy/cluster/mailpit\.yaml$' "$state/calls" &&
        [[ -n "$installed" && -n "$told" && "$installed" -lt "$told" ]] ||
        { echo "Mailpit was not installed first"; cat "$state/calls"; return 1; }
    grep -qF 'host: mailpit.mailpit.svc' "$state/application.yaml" &&
        grep -qF 'port: 1025' "$state/application.yaml" && grep -qF 'tls: none' "$state/application.yaml" &&
        grep -qF 'testInbox: true' "$state/application.yaml" &&
        ! grep -qiE 'user|password' "$state/application.yaml" || { cat "$state/application.yaml"; return 1; }
    ! grep -qiE 'mail|smtp' "$state/production.yaml" || { echo "the rehearsal has mail"; return 1; }
}
check "argocd-up installs Mailpit first and sends the demo's mail there, not the rehearsal's" mails_to_mailpit

rehearsal_names_its_release() {
    git clone -q "$origin" "$tmp/other"
    mkdir -p "$tmp/other/deploy/production"
    printf 'release: v0.2.0\n' > "$tmp/other/deploy/production/version.yaml"
    git -C "$tmp/other" add -A
    git -C "$tmp/other" commit -qm "production to v0.2.0"
    git -C "$origin" fetch -q "$tmp/other" main:main
    rm -rf "$tmp/other"
    cluster_just argocd-up || { said; return 1; }
    grep -q 'the rehearsal is v0.2.0, at https://skali-demo-production.localhost' "$tmp/said" || { said; return 1; }
}

runs_again() {
    local tip
    tip="$(test_tip)"
    : > "$state/calls"
    cluster_just argocd-up || { said; return 1; }
    [[ "$(test_tip)" == "$tip" ]] && ! grep -q '^docker build' "$state/calls" ||
        { echo "it rebuilt test"; return 1; }
}
check "argocd-up run again keeps the test environment as it is" runs_again
check "argocd-up names the release that the rehearsal runs, from the version file on main" rehearsal_names_its_release

# A cluster that is rebuilt has no database. An empty one under a name that the
# storage has backups under would have retention remove them (ADR 0035)
no_empty_database_over_backups() {
    fresh
    touch "$state/backups"
    echo skali-demo-production/database > "$state/backed-up"
    cluster_just argocd-up || { said; return 1; }
    [[ ! -e "$state/production.yaml" ]] || { echo "the rehearsal was set up"; return 1; }
    grep -q 'db-restore demo-production' "$tmp/said" && grep -q 'just db-backups-remove demo-production --production' "$tmp/said" &&
        ! grep -q 'backup-storage-delete' "$tmp/said" || { said; return 1; }
    # the database that is there is kept up, whatever the storage holds
    touch "$state/history"
    cluster_just argocd-up && [[ -e "$state/production.yaml" ]] || { said; return 1; }
}
check "argocd-up makes no empty rehearsal database over the backups of a lost one" no_empty_database_over_backups

keeps_helms_records_when_it_fails() {
    fresh
    touch "$state/fail-build"
    ! cluster_just argocd-up || { said; return 1; }
    ! grep -qE 'delete secret|^applied Application' "$state/calls" || { cat "$state/calls"; return 1; }
}
check "argocd-up leaves the demo to Helm when test cannot be built" keeps_helms_records_when_it_fails

# pull <number> <file> <text> [state] [fork]: a pull request on the remote that
# writes that file, on top of the main of now
pull() {
    git clone -q "$origin" "$tmp/other"
    echo "$3" > "$tmp/other/$2"
    git -C "$tmp/other" add "$2"
    git -C "$tmp/other" commit -qm "pull request $1"
    git -C "$origin" fetch -q "$tmp/other" "HEAD:refs/pull/$1/head"
    rm -rf "$tmp/other"
    printf '{"state":"%s","isCrossRepository":%s}\n' "${4:-OPEN}" "${5:-false}" > "$pulls/$1.json"
}
pull 487 first one
pull 490 second two

tries_pull_requests() {
    fresh argocd
    newer_main
    cluster_just try 487 490 || { said; return 1; }
    local ref
    for ref in main refs/pull/487/head refs/pull/490/head; do
        git -C "$origin" merge-base --is-ancestor "$ref" test || { echo "test lacks $ref"; return 1; }
    done
    [[ "$(git -C "$origin" show test:first),$(git -C "$origin" show test:second)" == one,two ]] &&
        grep -q 'https://skali-demo.localhost' "$tmp/said" || { said; return 1; }
}
check "just try 487 490 makes test the latest main plus both pull requests" tries_pull_requests

# the commit that names the images, which Argo CD's page shows
names_the_pull_requests() {
    local subject
    subject="$(git -C "$origin" log -1 --format=%s test)"
    [[ "$subject" == "test: main at $(git -C "$origin" rev-parse --short main) with #487, #490" ]] &&
        git -C "$origin" log -1 --format=%b test | grep -q '^skali-demo:' || { echo "$subject"; return 1; }
}
check "the commit on test that names the images also names the pull requests" names_the_pull_requests

# refused <args...>: just try fails, leaves test as it was and the working copy alone
refused() {
    local tip before
    fresh argocd
    tip="$(test_tip)" before="$(working_copy)"
    ! cluster_just try "$@" || { said; return 1; }
    [[ "$(test_tip)" == "$tip" ]] || { echo "test was pushed"; return 1; }
    [[ "$(working_copy)" == "$before" ]] || { echo "the working copy changed"; return 1; }
    ! grep -q '^docker build' "$state/calls" || { echo "it was built"; return 1; }
}

pull 491 first other
names_the_conflict() {
    refused 487 491 || return 1
    grep -q 'pull request #491 conflicts with main and #487, .*: first$' "$tmp/said" || { said; return 1; }
}
check "a conflict names the pull request and the files, and test is not pushed" names_the_conflict

pull 492 forked theirs OPEN true
refuses_a_fork() {
    refused 487 492 || return 1
    grep -q 'pull request #492 comes from a fork' "$tmp/said" || { said; return 1; }
    ! git -C "$folder" cat-file -e "$(git -C "$origin" rev-parse refs/pull/492/head)" 2> /dev/null ||
        { echo "its content was fetched"; return 1; }
}
check "a pull request from a fork is refused before it is fetched or built" refuses_a_fork

pull 493 closed gone CLOSED
pull 494 merged done MERGED
refuses_what_is_not_open() {
    local number message
    while read -r number message <&3; do
        refused 487 "$number" && grep -q "$message" "$tmp/said" || { said; return 1; }
    done 3<< 'CASES'
493 pull request #493 is closed
494 pull request #494 is already merged
999 there is no pull request #999
main 'main' is not the number of a pull request
CASES
}
check "a closed, merged or unknown pull request is refused and the message says which" refuses_what_is_not_open

explains_a_failed_rollout() {
    local before pointer
    fresh argocd
    before="$(working_copy)"
    touch "$state/fail-rollout"
    ! cluster_just try 487 || { said; return 1; }
    for pointer in 'api of [0-9a-f]* does not start' 'not healthy: .*api' "'just status demo'" "'just logs demo'" \
        'https://argocd.localhost'; do
        grep -q "$pointer" "$tmp/said" || { echo "no $pointer"; said; return 1; }
    done
    [[ "$(working_copy)" == "$before" ]] || { echo "the working copy changed"; return 1; }
}
check "a failed rollout names the part and points to status, logs and Argo CD's page" explains_a_failed_rollout

# no --force, which forces whatever is pushed: only the one refspec that names test
forces_only_test() {
    local pushes others
    pushes="$(grep -hE '^[^#]*git( -C "[^"]*")? push( |$)' "$repo/scripts/try.sh" "$repo/scripts/argocd.sh" | sed 's/^ *//')"
    [[ "$pushes" == 'git -C "$test_folder" push --quiet --no-follow-tags origin +HEAD:refs/heads/test' ]] ||
        { echo "$pushes"; return 1; }
    fresh argocd
    newer_main
    others="$(git -C "$origin" for-each-ref | grep -v 'refs/heads/test$')"
    cluster_just try 487 || { said; return 1; }
    [[ "$(git -C "$origin" for-each-ref | grep -v 'refs/heads/test$')" == "$others" ]] ||
        { echo "another ref changed"; return 1; }
}
check "test is the only branch that just try can force push" forces_only_test

# database <module version checksum>...: what the test database has applied
database() { printf '%s\n' "$@" > "$state/history"; }

# does_not_fit <message> [<number>...]: just try stops before the push
does_not_fit() {
    local message="$1" tip
    shift
    tip="$(test_tip)"
    newer_main
    ! cluster_just try "$@" || { said; return 1; }
    [[ "$(test_tip)" == "$tip" ]] || { echo "test was pushed"; return 1; }
    grep -q -- "$message" "$tmp/said" && grep -q -- '--recreate-database' "$tmp/said" || { said; return 1; }
    ! grep -q '^kubectl .* delete ' "$state/calls" || { echo "something was deleted"; return 1; }
}
has_one_more() {
    fresh argocd
    database 'skali 1 aaa' 'calendar 1 bbb' 'calendar 2 ccc'
    does_not_fit 'calendar: migration 2, which the new content lacks' 487
}
check "just try stops at a migration that the content lacks, also with a pull request" has_one_more

has_a_changed_one() {
    fresh argocd
    database 'skali 1 old' 'calendar 1 bbb'
    does_not_fit 'skali: migration 1, whose content has changed'
}
check "just try without a number stops at a migration whose content has changed" has_a_changed_one

keeps_a_gone_module() {
    fresh argocd
    database 'skali 1 aaa' 'calendar 1 bbb' 'gone 1 ccc'
    cluster_just try || { said; return 1; }
    ! grep -q '^kubectl .* delete ' "$state/calls" || { echo "something was deleted"; return 1; }
}
check "a module that the content does not have is no reason to stop" keeps_a_gone_module

recreates_the_database() {
    fresh argocd
    database 'skali 1 old'
    newer_main
    cluster_just try --recreate-database 487 || { said; return 1; }
    [[ "$(git -C "$origin" log -1 --format=%s test)" == *"with #487" ]] || { echo "test was not pushed"; return 1; }
    local deleted
    deleted="$(grep -E '^kubectl .* delete ' "$state/calls" | sed 's/.* delete /delete /; s/ --.*//')"
    [[ "$deleted" == $'delete cluster.postgresql.cnpg.io database\ndelete pod -l app.kubernetes.io/name=api' ]] &&
        ! grep -E '^kubectl .* delete ' "$state/calls" | grep -qv -- ' -n skali-demo ' ||
        { grep ' delete ' "$state/calls"; return 1; }
    # test first: Argo CD makes the database again as test has it
    [[ "$(call '^answered')" -lt "$(call ' delete cluster')" ]] || { cat "$state/calls"; return 1; }
}
check "just try --recreate-database deletes the test environment's database and nothing else" recreates_the_database

# --- a repo on Gitea: the test environment follows Gitea, the rehearsal GitHub ---

# GitHub has an older main, whose version file names what production runs
hub="$tmp/hub.git" config="$tmp/config" gitea=ssh://git@skali-gitea:2222/club/skali.git
git clone -q --bare "$origin" "$hub"
git -C "$hub" update-ref -d refs/heads/test
git clone -q "$hub" "$tmp/other"
mkdir -p "$tmp/other/deploy/production"
printf 'release: v0.7.0\n' > "$tmp/other/deploy/production/version.yaml"
git -C "$tmp/other" add -A
git -C "$tmp/other" commit -qm "production to v0.7.0"
git -C "$hub" fetch -q "$tmp/other" main:main
rm -rf "$tmp/other"
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.$hub.insteadOf" GIT_CONFIG_VALUE_0=https://hub.example/club/skali.git
export XDG_CONFIG_HOME="$config" GIT_SSH_VARIANT=ssh
echo '{"service": "gitea", "releases": "https://hub.example/club/skali"}' > "$repo/.skali.json"
git -C "$repo" remote set-url origin ssh://git@gitea.example:2222/club/skali.git
# answers `gt api repos/club/skali/pulls/<number>`, from what gh is given above
cat > "$tmp/bin/gt" << 'STUB'
#!/usr/bin/env bash
echo "gt $*" >> "$STATE/calls"
file="$PULLS/${2##*/}.json"
[[ -e "$file" ]] || { echo "gt: Not Found (HTTP 404)" >&2; exit 1; }
jq '{merged: (.state == "MERGED"), state: (if .state == "OPEN" then "open" else "closed" end),
    head: {repo_id: (if .isCrossRepository then 2 else 1 end)}, base: {repo_id: 1}}' "$file"
STUB
chmod +x "$tmp/bin/gt"

needs_a_key() {
    fresh
    ! cluster_just argocd-up && grep -q "run 'just read-key club skali' in skali-factory" "$tmp/said" || { said; return 1; }
    ! grep -qE '^(helm|kubectl) .*(install|apply|create)' "$state/calls" 2> /dev/null || { cat "$state/calls"; return 1; }
}
check "on Gitea argocd-up without a key names the command, and changes nothing" needs_a_key

mkdir -p "$config/skali-factory/read-keys/club-skali"
echo the-key > "$config/skali-factory/read-keys/club-skali/key"
echo '[skali-gitea]:2222 ssh-ed25519 AAAA' > "$config/skali-factory/read-keys/club-skali/known_hosts"

needs_gitea() {
    fresh
    touch "$state/no-gitea"
    ! cluster_just argocd-up && grep -q "Gitea does not run: run 'just dev' in skali-factory" "$tmp/said" || { said; return 1; }
}
check "on Gitea argocd-up says when Gitea does not run" needs_gitea

# Argo CD had the demo from GitHub, as before the move
moves_to_gitea() {
    fresh argocd https://hub.example/club/skali.git
    git -C "$origin" update-ref -d refs/heads/test
    ! cluster_just try && grep -q "run 'just argocd-up'" "$tmp/said" && [[ "$(test_tip)" == none ]] || { said; return 1; }
    cluster_just argocd-up || { said; return 1; }
    grep -q "repoURL: \"$gitea\"" "$state/application.yaml" && grep -q -- "- \"$gitea\"" "$state/project.yaml" ||
        { cat "$state/application.yaml" "$state/project.yaml"; return 1; }
    [[ -s "$state/test-at-apply" && "$(git -C "$origin" rev-parse 'test^')" == "$(git -C "$origin" rev-parse main)" ]] ||
        { echo "test was not made first"; return 1; }
    ! git -C "$hub" rev-parse -q --verify refs/heads/test > /dev/null || { echo "test is on GitHub"; return 1; }
}
check "argocd-up moves the test environment to Gitea, after test is there" moves_to_gitea

gives_the_key() {
    [[ "$(jq -r '[.metadata.labels[], .stringData.url, .stringData.sshPrivateKey] | join(" ")' "$state/key.json")" == \
        "repository $gitea the-key" ]] || { cat "$state/key.json"; return 1; }
    ! grep -q the-key "$tmp/said" "$state/calls" || { echo "the key is shown"; return 1; }
    grep -q -- '--set-file configs.ssh.extraHosts=.*/club-skali/known_hosts' "$state/calls" &&
        grep -q 'docker network connect --alias skali-gitea k3d-skali gitea-1' "$state/calls" ||
        { cat "$state/calls"; return 1; }
}
check "Argo CD gets the read-only key, and Gitea is in the cluster's network" gives_the_key

production_stays_on_github() {
    [[ "$(grep -c 'repoURL: "https://hub.example/club/skali.git"' "$state/production.yaml")" == 2 ]] &&
        ! grep -q skali-gitea "$state/production.yaml" || { cat "$state/production.yaml"; return 1; }
    grep -q 'the rehearsal is v0.7.0' "$tmp/said" || { said; return 1; }
}
check "the rehearsal of production follows GitHub, and its version file" production_stays_on_github

tries_from_gitea() {
    rm "$state/connected"
    cluster_just try 487 || { said; return 1; }
    git -C "$origin" merge-base --is-ancestor refs/pull/487/head test && [[ -e "$state/connected" ]] || { said; return 1; }
    ! grep -q '^gh ' "$state/calls" || { echo "GitHub was asked"; return 1; }
}
check "just try on Gitea asks Gitea about the pull request, and connects a new container" tries_from_gitea

refuses_on_gitea() {
    local number words
    pull 501 third three OPEN true
    while read -r number words; do
        ! cluster_just try "$number" && grep -q "$words" "$tmp/said" || { echo "$number"; said; return 1; }
    done << 'CASES'
494 pull request #494 is already merged
501 pull request #501 comes from a fork
999 there is no pull request #999
CASES
}
check "just try on Gitea refuses what is merged, a fork's or unknown" refuses_on_gitea

# --- another cluster name: a cluster of its own, beside the shared one ---

# port 1: nothing listens there, whatever else runs on this machine
own_cluster() { SKALI_CLUSTER=skali-rehearsal SKALI_HTTPS_PORT=1 "$@"; }

makes_a_cluster_of_its_own() {
    fresh
    rm -rf "$data/skali" "$data/skali-rehearsal"
    own_cluster cluster_just argocd-up || { said; return 1; }
    grep -q '^k3d cluster create skali-rehearsal .*--port 127.0.0.1:1:443@loadbalancer' "$state/calls" &&
        grep -q '^k3d image import .* --cluster skali-rehearsal$' "$state/calls" &&
        [[ -f "$data/skali-rehearsal/argocd-password" && -d "$data/skali-rehearsal/authority" && ! -e "$data/skali" ]] &&
        ! grep -qF -- "$data/skali/" "$state/calls" &&
        ! grep '^curl ' "$state/calls" | grep -qvF -- '--connect-to ::127.0.0.1:1 ' ||
        { said; cat "$state/calls"; return 1; }
}
check "SKALI_CLUSTER names a cluster of its own, with its own port and folder" makes_a_cluster_of_its_own

# the rehearsal check with a cluster of its own, which cannot be made here
cleans_up_its_own_cluster() {
    local line
    fresh
    touch "$state/fail-create"
    rm -rf "$data/skali" "$data/skali-rehearsal"
    mkdir -p "$repo/tiles/hello/backend/migrations"
    echo "SELECT 1;" > "$repo/tiles/hello/backend/migrations/0001_hello.sql"
    ! SKALI_HTTPS_PORT=1 cluster_just rehearsal-check --own-cluster || { said; return 1; }
    for line in 'k3d cluster create skali-rehearsal ' 'k3d cluster delete skali-rehearsal$' \
        'docker rm -f skali-rehearsal-cluster-git' 'docker volume ls .*skali-rehearsal-backup-storage' \
        'docker network rm k3d-skali-rehearsal$'; do
        grep -q "^$line" "$state/calls" || { echo "no call: $line"; said; cat "$state/calls"; return 1; }
    done
    ! grep -qE '^k3d .* skali( |$)|^docker (rm|volume rm|network rm) .*(skali-backup-storage|skali-rehearsal-git|k3d-skali$)' \
        "$state/calls" || { echo "the shared cluster's"; cat "$state/calls"; return 1; }
    [[ ! -e "$data/skali-rehearsal" ]] || { echo "its folder is left"; return 1; }
    grep -q '^FAILED  a scratch deployment' "$tmp/said" || { said; return 1; }
}
check "rehearsal-check --own-cluster removes its cluster and stand-ins, also when a step fails" cleans_up_its_own_cluster

# --- rehearsal-check --own-cluster and what it did not make ---

# From here on docker and k3d also show what $STATE/there-<what> says is there,
# as another run would have made it
mv "$tmp/bin/docker" "$tmp/bin/docker.plain"
mv "$tmp/bin/k3d" "$tmp/bin/k3d.plain"
cat > "$tmp/bin/docker" << 'STUB'
#!/usr/bin/env bash
there() { [[ -e "$STATE/there-$1" ]]; }
case "$*" in
    "ps -a --format {{.Names}}")
        ! there git || echo skali-rehearsal-cluster-git
        ! there storage || echo skali-rehearsal-backup-storage
        ;;
    "volume ls --format {{.Name}}") ! there volume || echo skali-rehearsal-backup-storage ;;
    "network ls --format {{.Name}}") ! there network || echo k3d-skali-rehearsal ;;
    "network create k3d-skali-rehearsal") [[ ! -e "$STATE/fail-claim" ]] || exit 1 ;;
    # the git server's image, built after the releases: where another's cluster
    # appears, and where a person presses Ctrl-C
    "build -q -t skali-rehearsal-cluster-git -")
        [[ ! -e "$STATE/appears" ]] || touch "$STATE/there-cluster"
        [[ ! -e "$STATE/stop" ]] || kill -TERM "$PPID"
        ;;
esac
exec "$(dirname "$0")/docker.plain" "$@"
STUB
cat > "$tmp/bin/k3d" << 'STUB'
#!/usr/bin/env bash
if [[ "$1 $2" == "cluster list" && -e "$STATE/there-cluster" ]]; then
    echo '[{"name":"skali-rehearsal","serversRunning":1}]'
    exit 0
fi
exec "$(dirname "$0")/k3d.plain" "$@"
STUB
chmod +x "$tmp/bin/docker" "$tmp/bin/k3d"

# the calls that make, change or remove a cluster or a stand-in
changing='^k3d (cluster (create|start|stop|delete)|image import)|^docker (run|rm|rmi|build|start|stop|exec|volume (create|rm)|network (create|rm|connect))( |$)'

# a run of the check, with the folder and the log of another one in place
checks_beside_another() {
    rm -rf "$data/skali" "$data/skali-rehearsal"
    mkdir -p "$data/skali-rehearsal" "$data/skali" "$repo/tiles/hello/backend/migrations"
    echo theirs > "$data/skali-rehearsal/theirs"
    echo "their log" > "$data/skali/rehearsal-cluster.log"
    echo "SELECT 1;" > "$repo/tiles/hello/backend/migrations/0001_hello.sql"
    ! SKALI_HTTPS_PORT=1 cluster_just rehearsal-check --own-cluster
}

refuses_what_is_there() {
    local what removal
    while read -r what removal; do
        fresh
        touch "$state/there-$what"
        checks_beside_another || { said; return 1; }
        grep -q 'another rehearsal is running, or one was left behind' "$tmp/said" &&
            grep -qxF "  $removal" "$tmp/said" || { echo "$what"; said; return 1; }
        ! grep -qE "$changing" "$state/calls" || { echo "$what"; cat "$state/calls"; return 1; }
        [[ -f "$data/skali-rehearsal/theirs" && "$(cat "$data/skali/rehearsal-cluster.log")" == "their log" ]] ||
            { echo "$what: files changed"; return 1; }
    done << 'CASES'
cluster k3d cluster delete skali-rehearsal
git docker rm -f skali-rehearsal-cluster-git
storage SKALI_CLUSTER=skali-rehearsal just backup-storage-delete
volume SKALI_CLUSTER=skali-rehearsal just backup-storage-delete
network docker network rm k3d-skali-rehearsal
CASES
}
check "rehearsal-check --own-cluster refuses a cluster or stand-in that is there, and changes nothing" \
    refuses_what_is_there

# another run takes the name between the look and the claim
loses_the_claim() {
    fresh
    touch "$state/fail-claim"
    checks_beside_another || { said; return 1; }
    ! grep -E "$changing" "$state/calls" | grep -qvx 'docker network create k3d-skali-rehearsal' &&
        [[ -f "$data/skali-rehearsal/theirs" && "$(cat "$data/skali/rehearsal-cluster.log")" == "their log" ]] ||
        { said; cat "$state/calls"; return 1; }
}
check "rehearsal-check --own-cluster changes nothing when another run takes the name first" loses_the_claim

# leaves_the_others <state file...>: a cluster appears while the releases are built
leaves_the_others() {
    local each
    fresh
    for each in appears "$@"; do touch "$state/$each"; done
    checks_beside_another || { said; return 1; }
    ! grep -qE '^k3d (cluster (create|start|delete)|image import)|^docker (rm -f skali-rehearsal-backup|volume rm|network rm)' \
        "$state/calls" || { said; cat "$state/calls"; return 1; }
}
leaves_the_others_after_a_failure() {
    leaves_the_others && grep -q '^FAILED ' "$tmp/said" && grep -q '^docker rm -f skali-rehearsal-cluster-git' "$state/calls" ||
        { said; return 1; }
}
check "rehearsal-check --own-cluster leaves a cluster that appeared meanwhile, and removes what it made" \
    leaves_the_others_after_a_failure
leaves_the_others_after_ctrl_c() {
    leaves_the_others stop && ! grep -q '^docker run -d --name skali-rehearsal-cluster-git' "$state/calls" &&
        ! grep -q '^docker rm -f' "$state/calls" || { said; cat "$state/calls"; return 1; }
}
check "rehearsal-check --own-cluster leaves what it did not make when it is stopped" leaves_the_others_after_ctrl_c

if ((failed)); then
    echo "$failed selftest check(s) failed."
    exit 1
fi
