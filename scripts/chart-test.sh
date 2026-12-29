#!/usr/bin/env bash
# Tests the Helm chart: it lints and renders it with the demo's values file, and
# an unknown value is refused. Run by test.sh on a full run, only in skali, so
# that a variant's CI needs no helm.
source "$(dirname "$0")/lib.sh"

command -v helm > /dev/null 2>&1 || die "helm is not installed: run 'just setup'"

chart="$SKALI_DIR/deploy/chart"
# the images have no default: cluster-up passes them
values=(-f "$SKALI_DIR/examples/demo/values.yaml" --set images.site=skali-demo-site:test
    --set images.program=skali-demo:test)

helm lint --quiet "$chart" "${values[@]}" >&2 || die "chart: lint failed"
echo "ok   chart: lints"

helm template skali-demo "$chart" "${values[@]}" > /dev/null || die "chart: does not render"
echo "ok   chart: renders"

# refuses <value>: a misspelled value stops the install
refuses() {
    local out
    ! out="$(helm template skali-demo "$chart" "${values[@]}" --set "$1=1" 2>&1)" ||
        die "chart: the unknown value '$1' is not refused"
    grep -qF "${1##*.}" <<< "$out" || die "chart: the refusal of '$1' does not name it: $out"
}
refuses adress
refuses resources.site.limits.memroy
echo "ok   chart: refuses an unknown value"

# the rehearsal of production: its values are read from the release's tag, its
# images from the version file
rehearsal="$(helm template skali-demo-production "$chart" -f "$SKALI_DIR/deploy/production/values.yaml" \
    --set images.site=ghcr.io/club/skali-demo-site@sha256:0000000000000000000000000000000000000000000000000000000000000000 \
    --set images.program=ghcr.io/club/skali-demo@sha256:0000000000000000000000000000000000000000000000000000000000000000)" ||
    die "chart: does not render with the values of production"
grep -qF 'host: "skali-demo-production.localhost"' <<< "$rehearsal" ||
    die "chart: production does not have its own address"
echo "ok   chart: renders with the values of the rehearsal too"

# rendered <template> [helm flags]: one template of the chart, as it installs
rendered() {
    local template="$1"
    shift
    helm template skali-demo "$chart" "${values[@]}" --show-only "templates/$template" "$@" ||
        die "chart: does not render $template"
}

# has <yaml> <line> <what>: the yaml has this line, at any indentation
has() {
    grep -qxF -- "$2" <(sed -E 's/^ *(- )?//' <<< "$1") || die "chart: $3 (no line '$2')"
}

# line <yaml> <line>: the number of the first such line, at any indentation
line() {
    sed -E 's/^ *(- )?//' <<< "$1" | grep -nxF -m 1 -- "$2" | cut -d : -f 1
}

api="$(rendered api.yaml)" || exit 1
has "$api" 'initContainers:' "api has no init container"
has "$api" 'args: ["migrate"]' "api does not migrate"
has "$api" 'args: ["serve"]' "api does not serve"
[[ "$(line "$api" 'initContainers:')" -lt "$(line "$api" 'args: ["migrate"]')" &&
    "$(line "$api" 'args: ["migrate"]')" -lt "$(line "$api" 'containers:')" &&
    "$(line "$api" 'containers:')" -lt "$(line "$api" 'args: ["serve"]')" ]] ||
    die "chart: api does not migrate in an init container before it serves"
echo "ok   chart: migrates before it serves"

has "$api" 'type: Recreate' "the old version of api is not stopped first"
has "$api" 'replicas: 1' "more than one api runs"
echo "ok   chart: never runs two versions at once"

routes="$(rendered ingress.yaml | awk '
    $1 == "-" && $2 == "path:" { path = $3 }
    $1 == "service:" { in_service = 1; next }
    in_service && $1 == "name:" { print path " " $2; in_service = 0 }')"
[[ "$routes" == $'/api api\n/mcp api\n/ site' ]] ||
    die "chart: /api and /mcp must go to api and the rest to site, got: $routes"
echo "ok   chart: sends /api and /mcp to api, the rest to site"

database="$(rendered database.yaml)" || exit 1
has "$database" 'encoding: UTF8' "the database's encoding is not set"
has "$database" 'localeCollate: en_US.utf8' "the database's collation is not set"
has "$database" 'localeCType: en_US.utf8' "the database's character type is not set"
grep -qE "^ *imageName: \S+:$SKALI_POSTGRES_MAJOR\." <<< "$database" ||
    die "chart: the database is not Postgres $SKALI_POSTGRES_MAJOR, as SKALI_POSTGRES_MAJOR in lib.sh says"
echo "ok   chart: creates a Postgres $SKALI_POSTGRES_MAJOR with an explicit locale"

# Argo CD renders the chart without a cluster and applies it as it is
! grep -rqE 'helm\.sh/hook|lookup |rand(Alpha|AlphaNum|Ascii|Numeric|Bytes)|uuidv4|genCA|genSignedCert' \
    "$chart/templates" || die "chart: has an install hook, a random value or a look-up in the cluster"
echo "ok   chart: has no hooks, random values or look-ups"

refuses database.sise
refuses resources.api.limits.memroy
echo "ok   chart: refuses an unknown value of api and the database"

tick="$(rendered tick.yaml)" || exit 1
has "$tick" 'kind: CronJob' "the tick is no CronJob"
has "$tick" 'args: ["tick"]' "the CronJob does not run skali tick"
has "$tick" 'schedule: "0 5 * * *"' "the tick is not run daily at 05:00"
has "$tick" 'timeZone: "Europe/Stockholm"' "the tick's timezone is not Europe/Stockholm"
other="$(rendered tick.yaml --set-string 'tick.schedule=30 2 * * *' \
    --set-string tick.timeZone=Europe/Helsinki)" || exit 1
has "$other" 'schedule: "30 2 * * *"' "a deployment cannot set the tick's time"
has "$other" 'timeZone: "Europe/Helsinki"' "a deployment cannot set the tick's timezone"
echo "ok   chart: runs skali tick daily, at a time a deployment can set"

# program <yaml> <args line>: the image and settings of the container with these args
program() {
    sed -E 's/^ *(- )?//' <<< "$1" | awk -v args="$2" '
        $0 == args { found = 1; next }
        found && /^image:/ { printing = 1 }
        printing { print }
        printing && /^drop:/ { exit }'
}
served="$(program "$api" 'args: ["serve"]')"
[[ -n "$served" && "$(program "$tick" 'args: ["tick"]')" == "$served" ]] ||
    die "chart: the tick does not have the same image and settings as api"
echo "ok   chart: runs the tick with the image and database settings of api"
refuses tick.shedule

has "$tick" 'concurrencyPolicy: Forbid' "two ticks can overlap"
echo "ok   chart: never overlaps two ticks"

# a tick that cannot do its work ends non-zero: one attempt, then a failed job
has "$tick" 'backoffLimit: 0' "a failed tick is retried"
has "$tick" 'restartPolicy: Never' "a failed tick is restarted in its pod"
echo "ok   chart: shows a failed tick as a failed job, not retried"

# with a deadline, a tick missed for longer than it would be skipped, not run late
! grep -qE '^ *(startingDeadlineSeconds|suspend):' <<< "$tick" ||
    die "chart: a tick missed while the cluster was stopped is not run when it is back"
echo "ok   chart: runs a missed tick when the cluster is back"

# right after a stopped cluster starts, the missed tick comes before the database is up
has "$tick" 'initContainers:' "the tick does not wait for the database"
has "$tick" 'name: wait-for-database' "the tick does not wait for the database"
grep -qF 'pg_isready' <<< "$tick" || die "chart: the tick does not ask whether the database is up"
has "$tick" 'timeout' "the tick waits for the database for ever"
echo "ok   chart: waits for the database, for a limited time, before the tick"

# mail (ADR 0031): without settings nothing about it is rendered, and no
# example has any
for example in "$SKALI_DIR"/examples/*/values.yaml; do
    out="$(helm template skali-demo "$chart" "${values[@]}" -f "$example")" ||
        die "chart: does not render with $example"
    ! grep -q 'SKALI_SMTP' <<< "$out" || die "chart: $example sets up mail"
done
echo "ok   chart: sets up no mail for the examples"

mail=(--set mail.host=smtp.club.example --set mail.port=2525 --set mail.tls=tls
    --set mail.user=panel --set mail.from=panel@club.example
    --set-string 'mail.fromName=Example Club' --set mail.testInbox=true
    --set mail.passwordSecret.name=mail --set mail.passwordSecret.key=smtp-password)
api_mail="$(rendered api.yaml "${mail[@]}")" || exit 1
tick_mail="$(rendered tick.yaml "${mail[@]}")" || exit 1
for container in "$(program "$api_mail" 'args: ["serve"]')" "$(program "$tick_mail" 'args: ["tick"]')"; do
    for setting in HOST=smtp.club.example PORT=2525 TLS=tls USER=panel FROM=panel@club.example \
        'FROM_NAME=Example Club' TEST_INBOX=true; do
        [[ "$(grep -A 1 -xF "name: SKALI_SMTP_${setting%%=*}" <<< "$container")" == \
        "name: SKALI_SMTP_${setting%%=*}"$'\n'"value: \"${setting#*=}\"" ]] ||
            die "chart: api and tick must have SKALI_SMTP_${setting%%=*}"
    done
    [[ "$(grep -A 4 -xF 'name: SKALI_SMTP_PASSWORD' <<< "$container")" == \
    $'name: SKALI_SMTP_PASSWORD\nvalueFrom:\nsecretKeyRef:\nname: "mail"\nkey: "smtp-password"' ]] ||
        die "chart: the mail password of api and tick must come from the Secret"
done
echo "ok   chart: gives api and tick the mail settings, the password from a Secret"

# skali refuses settings that are only partly filled in, so it has to get them
partly="$(rendered api.yaml --set mail.from=panel@club.example)" || exit 1
has "$partly" 'name: SKALI_SMTP_FROM' "a sender address with no host does not reach skali"
refuses mail.hots
echo "ok   chart: passes partly filled mail settings on, and refuses an unknown one"

# the deployment's key (ADR 0033): only with a Secret that is named, and then
# in every container that runs skali
! grep -q 'SKALI_SECRET_KEY' <<< "$api$tick" || die "chart: sets a secret key that no Secret was named for"
# secret_key_of <args line> <yaml>: how that container gets the key
secret_key_of() {
    grep -A 4 -xF 'name: SKALI_SECRET_KEY' <<< "$(program "$2" "$1")"
}
for named in "deployment-key --set secretKeySecret.key=deployment-key" "secret-key"; do
    read -r key flags <<< "$named"
    # shellcheck disable=SC2086
    api_key="$(rendered api.yaml --set secretKeySecret.name=skali $flags)" || exit 1
    # shellcheck disable=SC2086
    tick_key="$(rendered tick.yaml --set secretKeySecret.name=skali $flags)" || exit 1
    expected=$'name: SKALI_SECRET_KEY\nvalueFrom:\nsecretKeyRef:\nname: "skali"\nkey: "'"$key"'"'
    [[ "$(secret_key_of 'args: ["migrate"]' "$api_key")" == "$expected" &&
        "$(secret_key_of 'args: ["serve"]' "$api_key")" == "$expected" &&
        "$(secret_key_of 'args: ["tick"]' "$tick_key")" == "$expected" ]] ||
        die "chart: api, migrate and tick must get SKALI_SECRET_KEY from the Secret, key $key"
done
refuses secretKeySecret.nmae
echo "ok   chart: gives api, migrate and tick the secret key from a named Secret"

# the schema is where a deployment looks up what it can set
undescribed="$(jq -r '[paths(objects) as $path
    | select($path | length > 1 and .[-2] == "properties")
    | select(getpath($path) | has("description") or has("$ref") | not)
    | $path | map(select(. != "properties")) | join(".")] | join(", ")' "$chart/values.schema.json")"
[[ -z "$undescribed" ]] || die "chart: values without a description in the schema: $undescribed"
echo "ok   chart: describes every value"

# Argo CD may own the deployment: it must never take the data with it
has "$database" 'argocd.argoproj.io/sync-options: Prune=false,Delete=false' \
    "Argo CD may remove the database"
echo "ok   chart: protects the database from removal by Argo CD"
# the old database stays after a switch (ADR 0035): without this the
# Application is out of step with git until it is removed
has "$database" 'argocd.argoproj.io/compare-options: IgnoreExtraneous' \
    "a database that git no longer names leaves Argo CD out of step"
echo "ok   chart: keeps Argo CD in step when an old database is kept"

# Backups (ADR 0035): off unless a deployment switches them on
! grep -qE 'barman|ObjectStore|ScheduledBackup' <<< "$(helm template skali-demo "$chart" "${values[@]}")" ||
    die "chart: has backups without being told to"
for example in "$SKALI_DIR"/examples/*/values.yaml; do
    out="$(helm template skali-demo "$chart" "${values[@]}" -f "$example")" ||
        die "chart: does not render with $example"
    ! grep -qE 'barman|ScheduledBackup' <<< "$out" || die "chart: $example has backups"
done
echo "ok   chart: has no backups unless they are switched on, and no example has"

on=(--set backups.enabled=true --namespace skali-club)
store="$(rendered backup.yaml "${on[@]}")" || exit 1
has "$store" 'kind: ObjectStore' "backups on give no storage for them"
has "$store" 'destinationPath: s3://skali-backups/skali-club' "a deployment has no place of its own in the storage"
has "$store" 'endpointURL: http://skali-backup-storage:9000' "the backups do not go to the storage"
has "$store" 'retentionPolicy: "7d"' "old backups are not removed after 7 days"
has "$store" 'kind: ScheduledBackup' "backups on give no schedule"
has "$store" 'schedule: "0 0 3 * * *"' "there is not one base backup a day"
has "$store" 'immediate: true' "a new database gets no first backup at once"
has "$store" 'method: plugin' "the base backup is not made by the plugin"
kept="$(rendered backup.yaml "${on[@]}" --set backups.retention=30d)" || exit 1
has "$kept" 'retentionPolicy: "30d"' "a deployment cannot set how long backups are kept"
echo "ok   chart: backs up daily to a place of its own, and removes old backups after a set time"

backed_up="$(rendered database.yaml "${on[@]}")" || exit 1
has "$backed_up" 'name: barman-cloud.cloudnative-pg.io' "the database does not have the backup plugin"
has "$backed_up" 'isWALArchiver: true' "the database's log is not written to the storage"
# the database's own name (ADR 0035 P3)
has "$backed_up" 'serverName: database' "the backups are not filed under the database's own name"
# CloudNativePG refuses to write where another database's backups are; nothing turns that off
! grep -rq 'skipEmptyWalArchiveCheck' "$SKALI_DIR/deploy" ||
    die "chart: turns off the check that keeps a database from writing over another's backups"
echo "ok   chart: writes the log under the database's own name, with the empty-archive check on"

refuses backups.enabeld
! helm template skali-demo "$chart" "${values[@]}" --set backups.retention=forever > /dev/null 2>&1 ||
    die "chart: a retention that the storage cannot read is not refused"
grep -qE 'kind: ScheduledBackup' <<< "$rehearsal" || die "chart: the rehearsal has no backups"
echo "ok   chart: backs up the rehearsal, and refuses an unknown value of backups"

# The database's name (ADR 0035 P4): `database` unless a deployment names
# another, and the connection secret and the backup name follow it
# named <name> [helm flags]: the database, the program and the backups go by it
named() {
    local name="$1" all
    shift
    all="$(helm template skali-demo "$chart" "${values[@]}" "${on[@]}" "$@")" || die "chart: does not render"
    [[ "$(awk 'BEGIN { RS = "\n---\n" } /\nkind: Cluster\n/' <<< "$all" | grep -m 1 -E '^  name: ')" == "  name: $name" ]] ||
        die "chart: the database is not named $name"
    [[ "$(grep -cE "^ +name: $name-app$" <<< "$all")" == 4 ]] ||
        die "chart: migrate, api, the tick and its wait do not all connect with the secret $name-app"
    grep -qE "^ +serverName: $name$" <<< "$all" || die "chart: the backups are not filed under $name"
    [[ "$(awk 'BEGIN { RS = "\n---\n" } /\nkind: ScheduledBackup\n/' <<< "$all" | grep -cE "^ +name: $name$")" == 2 ]] ||
        die "chart: the schedule does not back up $name, or is not named after it"
}
named database
named database-restored --set database.name=database-restored
echo "ok   chart: names the database, its secret and its backups by one value, database by default"

# the old database stays when the name changes: Helm removes what a chart no
# longer has, unless told to keep it
has "$database" 'helm.sh/resource-policy: keep' "Helm removes the old database after a switch"
echo "ok   chart: keeps the old database when Helm installs another name"
! helm template skali-demo "$chart" "${values[@]}" --set database.name=Not_A_Name > /dev/null 2>&1 ||
    die "chart: a database name that Kubernetes cannot use is not refused"

# what `just db-restore` renders: a database made from another's backups. It has
# the one way of being made, since CloudNativePG allows only one
restore="$(rendered database.yaml "${on[@]}" --set database.name=database-restored \
    --set database.restore.from=database --set-string database.restore.targetTime=2026-12-28T10:00:00Z)" || exit 1
has "$restore" 'recovery:' "a restored database is not made by recovery"
has "$restore" 'targetTime: "2026-12-28T10:00:00Z"' "a restore does not stop at its time"
has "$restore" 'serverName: database' "a restore does not read the old database's backups"
has "$restore" 'serverName: database-restored' "a restored database is not backed up under its own name"
! grep -q 'initdb' <<< "$restore" || die "chart: a restored database is also made empty"
refuses database.restore.form
echo "ok   chart: restores into a new database that writes under its own name"

# What Argo CD is given (deploy/cluster/argocd)
argocd="$SKALI_DIR/deploy/cluster/argocd"
[[ -f "$argocd/project.yaml" && -f "$argocd/application.yaml" ]] || die "argocd: no project or Application"

# group/kind of everything the chart has, and of everything the project allows
rendered_kinds="$(helm template skali-demo "$chart" "${values[@]}" | awk '
    $1 == "apiVersion:" && /^apiVersion/ { group = index($2, "/") ? substr($2, 1, index($2, "/") - 1) : "" }
    /^kind:/ { print group "/" $2 }' | sort -u)"
allowed_kinds="$(sed -nE 's/^ *- \{ group: "?([a-z0-9.-]*)"?, kind: ([A-Za-z]+) \}$/\1\/\2/p' "$argocd/project.yaml" | sort -u)"
[[ "$rendered_kinds" == "$allowed_kinds" ]] ||
    die "argocd: the project allows [$(tr '\n' ' ' <<< "$allowed_kinds")], the chart has [$(tr '\n' ' ' <<< "$rendered_kinds")]"
project="$(cat "$argocd/project.yaml")"
has "$project" 'namespace: skali-demo' "the project does not name the test namespace"
[[ "$(grep -c 'namespace: ' <<< "$project")" == 2 ]] || die "argocd: the project allows more than one namespace"
has "$project" '"@REPO_URL@"' "the project does not allow this repo"
[[ "$(grep -c 'REPO_URL@"$' <<< "$project")" == 1 ]] || die "argocd: the project has no single repo"
! grep -qE 'clusterResourceWhitelist|"\*"|'"'\*'" <<< "$project" || die "argocd: the project allows too much"
echo "ok   argocd: the test project allows this repo, its namespace and the chart's kinds only"

application="$(cat "$argocd/application.yaml")"
# the chart's selectors hold the release's name, which cannot be changed later
has "$application" 'name: skali-demo' "the Application does not have the Helm release's name"
has "$application" 'releaseName: skali-demo' "the Application's release has another name"
has "$application" 'targetRevision: test' "the Application does not follow the test branch"
has "$application" 'prune: true' "what git no longer has is not removed"
has "$application" 'selfHeal: true' "a change made by hand is not put back"
! grep -q 'finalizers' <<< "$application" || die "argocd: deleting the Application would delete the deployment"
echo "ok   argocd: the test Application follows test, under the release's name"

# The rehearsal (production.yaml): its own project, and an ApplicationSet that
# follows the version file on main
[[ -f "$argocd/production.yaml" ]] || die "argocd: no project and ApplicationSet for production"
# document <kind>: that part of production.yaml
document() {
    awk -v kind="kind: $1" 'BEGIN { RS = "\n---\n" } index("\n" $0 "\n", "\n" kind "\n")' "$argocd/production.yaml"
}
project="$(document AppProject)"
allowed_kinds="$(sed -nE 's/^ *- \{ group: "?([a-z0-9.-]*)"?, kind: ([A-Za-z]+) \}$/\1\/\2/p' <<< "$project" | sort -u)"
[[ "$(awk '/^apiVersion:/ { group = index($2, "/") ? substr($2, 1, index($2, "/") - 1) : "" }
    /^kind:/ { print group "/" $2 }' <<< "$rehearsal" | sort -u)" == "$allowed_kinds" ]] ||
    die "argocd: the production project allows other kinds than the chart has"
has "$project" 'namespace: skali-demo-production' "the project does not name the rehearsal's namespace"
[[ "$(grep -c 'namespace: ' <<< "$project")" == 2 ]] || die "argocd: the production project allows more than one namespace"
has "$project" '"@REPO_URL@"' "the production project does not allow this repo"
[[ "$(grep -c 'REPO_URL@"$' <<< "$project")" == 1 ]] || die "argocd: the production project has no single repo"
! grep -qE 'clusterResourceWhitelist|"\*"|'"'\*'" <<< "$project" || die "argocd: the production project allows too much"
echo "ok   argocd: the production project allows this repo, its namespace and the chart's kinds only"

follower="$(document ApplicationSet)"
has "$follower" 'path: deploy/production/version.yaml' "production does not follow the version file"
has "$follower" 'revision: main' "the version file is not read from main"
has "$follower" 'targetRevision: "{{.release}}"' "the chart is not that of the release's tag"
has "$follower" 'value: "{{.images.program}}"' "the program is not the image the file names"
has "$follower" 'value: "{{.images.site}}"' "the site is not the image the file names"
# a release from before the value is given no name (its chart refuses it)
has "$follower" '{{- if hasKey . "database" }}' "production is given a database name when its version file has none"
has "$follower" '{name: database.name, value: "{{.database}}"}' "production is not given the version file's database"
has "$follower" 'applicationsSync: create-update' "Argo CD may delete production's Application"
has "$follower" 'preserveResourcesOnDeletion: true' "what runs may go when the Application does"
! grep -q 'finalizers' <<< "$follower" || die "argocd: deleting the Application would delete production"
echo "ok   argocd: production follows the version file, and is never removed"
