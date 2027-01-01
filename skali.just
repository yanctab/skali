# The recipes every skali repo has. A variant repo gets them with
#     import 'skali/skali.just'
# Recipes are thin: each calls a script in skali's scripts/ folder (or the
# skali program). The first argument is what the recipe acts on; further
# options are flags handed to the script.

skali_dir := source_directory()

export SKALI_DIR := skali_dir
export REPO_DIR := justfile_directory()
export INVOCATION_DIR := invocation_directory()

# install the tools needed to work on this repo, the git hooks and the Claude Code plugins
[no-exit-message]
setup:
    @"{{ skali_dir }}/scripts/setup.sh"

# build a variant and serve it locally; without one: the repo's only variant, else demo, with panel-skali.json if there is one
dev variant="":
    @"{{ skali_dir }}/scripts/dev.sh" {{ variant }}

# create an admin on the local database and print the one-time setup link
[positional-arguments]
[no-exit-message]
admin-create variant email *flags:
    @"{{ skali_dir }}/scripts/admin.sh" create "$@"

# run `skali admin` for a variant on the local database, e.g. just admin demo audit --as ann@club.example
[positional-arguments]
[no-exit-message]
admin variant *args:
    @"{{ skali_dir }}/scripts/admin.sh" run "$@"

# run `skali mail` for a variant on the local database, e.g. just mail demo test --to bo@club.example --as ann@club.example
[positional-arguments]
[no-exit-message]
mail variant *args:
    @"{{ skali_dir }}/scripts/mail.sh" "$@"

# run any command of a variant's program on the local database, e.g. just run demo calendar source list --as ann@club.example
[positional-arguments]
[no-exit-message]
run variant *args:
    @"{{ skali_dir }}/scripts/run.sh" "$@"

# run what is due in every module of a variant once, on the local database (skali tick)
[no-exit-message]
tick variant:
    @"{{ skali_dir }}/scripts/run.sh" {{ variant }} tick

# load example users with known passwords into the local development database
[no-exit-message]
seed variant:
    @"{{ skali_dir }}/scripts/seed.sh" {{ variant }}

# build the skali program and the frontend for a variant (add --release for an optimized build)
[no-exit-message]
build variant *flags:
    @"{{ skali_dir }}/scripts/build.sh" {{ variant }} --panel-note {{ flags }}

# format the code, so that the format check in lint passes
fmt:
    @"{{ skali_dir }}/scripts/fmt.sh"

# format check and static analysis (--list-old-pages once: list the pages with written-in text or their own locale calls)
[no-exit-message]
lint *flags:
    @"{{ skali_dir }}/scripts/lint.sh" {{ flags }}

# fast check of one file
[no-exit-message]
lint-file path:
    @"{{ skali_dir }}/scripts/lint-file.sh" "{{ path }}"

# run all tests and check every variant, or one tile's or crate's tests (just test hello)
[no-exit-message]
test *args:
    @"{{ skali_dir }}/scripts/test.sh" {{ args }}

# test skali's recipes the way a variant repo uses them (skali only)
selftest:
    @"{{ skali_dir }}/scripts/selftest.sh"

# remove the build output of this checkout (target/)
[no-exit-message]
clean:
    @"{{ skali_dir }}/scripts/clean.sh"

# remove the worktrees whose work is merged (flags: --dry-run, --targets-only, --closed)
[no-exit-message]
clean-worktrees *flags:
    @"{{ skali_dir }}/scripts/clean-worktrees.sh" {{ flags }}

# make the machine ready for the checks: Docker and the database
[no-exit-message]
up:
    @"{{ skali_dir }}/scripts/up.sh" up

# stop what `just up` started: the local Postgres, as db-down does
[no-exit-message]
down:
    @"{{ skali_dir }}/scripts/up.sh" down

# check that Docker and the database are ready, without starting anything
[no-exit-message]
ready:
    @"{{ skali_dir }}/scripts/up.sh" ready

# start a local Postgres for development and tests
[no-exit-message]
db-up:
    @"{{ skali_dir }}/scripts/db.sh" up

# stop the local Postgres
[no-exit-message]
db-down:
    @"{{ skali_dir }}/scripts/db.sh" down

# drop the leftover test databases of test runs that are no longer alive
[no-exit-message]
db-sweep:
    @"{{ skali_dir }}/scripts/db-sweep.sh"

# make this machine's age key, which the secrets are encrypted to; never overwrites one
[no-exit-message]
secrets-key:
    @"{{ skali_dir }}/scripts/secrets.sh" key

# open a deployment's secrets in your editor, and save them encrypted, e.g. just secrets-edit demo-production
[no-exit-message]
secrets-edit deployment:
    @"{{ skali_dir }}/scripts/secrets.sh" edit "{{ deployment }}"

# decrypt a deployment's secrets and put them into the local cluster, e.g. just secrets-apply demo-production
[no-exit-message]
secrets-apply deployment:
    @"{{ skali_dir }}/scripts/secrets.sh" apply "{{ deployment }}"

# check the age key for a deployment's secrets, without showing it, e.g. just secrets-check demo-production
[no-exit-message]
secrets-check deployment:
    @"{{ skali_dir }}/scripts/secrets.sh" check "{{ deployment }}"

# encrypt a deployment's secrets anew for the keys in .sops.yaml, e.g. just secrets-rekey demo-production --old-key ~/.config/sops/age/old.txt --production
[positional-arguments]
[no-exit-message]
secrets-rekey deployment *args:
    @"{{ skali_dir }}/scripts/secrets.sh" rekey "$@"

# start the storage of the backups on this machine, with the access in a deployment's secrets
[no-exit-message]
backup-storage-up deployment:
    @"{{ skali_dir }}/scripts/backup-storage.sh" up "{{ deployment }}"

# stop the storage of the backups; what is in it is kept
[no-exit-message]
backup-storage-down:
    @"{{ skali_dir }}/scripts/backup-storage.sh" down

# delete the storage of the backups and every backup in it
[no-exit-message]
backup-storage-delete:
    @"{{ skali_dir }}/scripts/backup-storage.sh" delete

# create or update the local Kubernetes cluster and check its address; without a variant: the repo's only one, else demo; a deployment that Argo CD owns is left alone
[no-exit-message]
cluster-up variant="":
    @"{{ skali_dir }}/scripts/cluster.sh" up {{ variant }}

# remove the local cluster and all its data; the certificate authority is kept
[no-exit-message]
cluster-down:
    @"{{ skali_dir }}/scripts/cluster.sh" down

# make this machine and your browsers trust the local cluster's certificate authority (asks for sudo)
[no-exit-message]
cluster-trust:
    @"{{ skali_dir }}/scripts/cluster-trust.sh"

# run any command of a variant's program in the local cluster, e.g. just cluster-run demo admin create --email ann@club.example
[positional-arguments]
[no-exit-message]
cluster-run variant *args:
    @"{{ skali_dir }}/scripts/cluster-run.sh" "$@"

# install Argo CD in the local cluster and hand it the demo, as the test environment (skali only)
[no-exit-message]
argocd-up:
    @"{{ skali_dir }}/scripts/argocd.sh"

# make the branch test the latest main and the pull requests given, built here, and wait for Argo CD (skali only)
[positional-arguments]
[no-exit-message]
try *args:
    @"{{ skali_dir }}/scripts/try.sh" "$@"

# show what a deployment in the local cluster runs and whether it is healthy
[no-exit-message]
status variant:
    @"{{ skali_dir }}/scripts/cluster-status.sh" {{ variant }}

# print the logs of api, also its migration's, of a deployment in the local cluster
[no-exit-message]
logs variant:
    @"{{ skali_dir }}/scripts/cluster-logs.sh" {{ variant }}

# what skali's CI runs: lint, then test
ci-gate: lint test

# the full run, which a variant's CI runs: lint, then test, then selftest
ci: lint test selftest

# create the folder for a new tile
[no-exit-message]
new-tile id:
    @"{{ skali_dir }}/scripts/new-tile.sh" {{ id }}

# print what a variant's build contains (add --json for tools)
[no-exit-message]
describe variant *flags:
    @"{{ skali_dir }}/scripts/build.sh" {{ variant }} --program-only --quiet > /dev/null
    @"{{ justfile_directory() }}/target/variant/{{ variant }}/debug/skali" describe {{ flags }}

# list the tiles of a variant and whether its panel config has them (add --json for tools)
[no-exit-message]
tiles variant *flags:
    @"{{ skali_dir }}/scripts/tiles.sh" {{ variant }} {{ flags }}

# write a first panel-<variant>.json with every tile of the variant; never overwrites
[no-exit-message]
panel-init variant:
    @"{{ skali_dir }}/scripts/panel-init.sh" {{ variant }}

# generate the API documentation of the crates
docs:
    cargo doc --workspace --no-deps

# build the images of a variant: the program and the site
[no-exit-message]
package variant="":
    @"{{ skali_dir }}/scripts/package.sh" {{ variant }}

# build, check and publish a release of what has changed on main; CI's release job runs it (skali only)
[no-exit-message]
release:
    @"{{ skali_dir }}/scripts/release.sh"

# show what production runs and what is newer; with a version, open the pull request that moves it, also to another database with --database <name> (skali only)
[positional-arguments]
[no-exit-message]
deploy *args:
    @"{{ skali_dir }}/scripts/deploy.sh" "$@"

# restore a deployment's backups to a time, into a new database, e.g. just db-restore demo-production --to "2026-12-28 13:30:00Z"
[positional-arguments]
[no-exit-message]
db-restore deployment *args:
    @"{{ skali_dir }}/scripts/db-restore.sh" restore "$@"

# remove a database of a deployment that is no longer used; its backups are kept
[positional-arguments]
[no-exit-message]
db-remove deployment database:
    @"{{ skali_dir }}/scripts/db-restore.sh" remove "$@"

# remove every backup of a deployment that no longer runs from the backup storage; shows them and asks first
[positional-arguments]
[no-exit-message]
db-backups-remove deployment *args:
    @"{{ skali_dir }}/scripts/db-restore.sh" remove-backups "$@"
