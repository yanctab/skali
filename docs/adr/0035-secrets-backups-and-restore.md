# ADR 0035: Secrets, backups and restore

- Status: Accepted
- Date: 2026-12-27
- Decided: 2026-12-27, by the developer, on PR #771 (given through the session that orchestrates):
  each proposal as recommended, with the addition on which repo holds a deployment's secrets (P8,
  P9)
- Changes: ADR 0008 (§2: who decrypts secrets, and which backup tool; §5: what is built now and what
  waits), ADR 0004 ("Secrets": decrypted on the developer's machine and put into the cluster, not
  copied to a server), ADR 0026 (§3: what the second step adds), ADR 0027 (§5: restoring is now
  decided). See "Edits made in other documents" at the end.

The points under [Proposals](#proposals) were approved as they read here.

## Context

- A deployment keeps everything in its database, and nothing makes a copy of it. A mistake in the
  data, a lost cluster or a bad update cannot be undone (PRD #541).
- An update with a migration cannot be taken back without a database from before it: `skali
  migrate` refuses a newer database (ADR 0027 §5). Until restoring is built, `just deploy` refuses
  to go back past a migration.
- The database runs under CloudNativePG, an operator: a program in the cluster that makes and
  looks after the Postgres of each deployment. The cluster has chart 0.30.0, which is operator
  1.31.0 (`SKALI_CNPG_CHART_VERSION` in `scripts/lib.sh`), and cert-manager v1.22.0.
- Storage for backups needs a password, and there is no way yet to give a deployment a secret that
  is not made in the cluster. The mail password is a Secret made by hand.
- **New since the PRD:** ADR 0033 §2 adds `SKALI_SECRET_KEY`, the deployment's key that encrypts
  the stored mail password. It must not be lost with the cluster, and it must not be kept where the
  database's backups are: a backup and the key together give the password away.
- An earlier draft of this record was part of PR #540 (its first commit); the parts on Argo CD and
  releases became ADR 0027.
- Facts below were checked on 2026-12-27 in the tools' own documentation and release pages.
  "Confirmed" names the page; "to be shown" names the slice that has to try it.

## Decision

These were decided with PRD #541.

### 1. A standard tool makes the backups

skali writes no backup code of its own. It adds only what makes the tool easy to use: chart values
that switch backups on, the age of the latest backup in `just status`, `just db-restore`, and the
switch to a restored database by `just deploy`. Which tool is the first proposal (P1).

### 2. A restore makes a new database, and the switch is a merge

- A restore always makes a **new** database next to the running one, and never touches the running
  one. So a restore cannot make things worse.
- The restored database can be looked at before anything uses it.
- The switch to it is a merged change of the version file (ADR 0027 §2), like a new version. The
  old database is kept until a command removes it.

### 3. Secrets are encrypted in git and decrypted on the developer's machine

- Secrets are in git, encrypted with **sops** and **age** (ADR 0004): sops encrypts the values of
  a file, age is the key pair it uses.
- A recipe decrypts them **on the developer's machine** and puts them into the cluster as
  Kubernetes Secrets. The chart only names them; it never makes them.
- **Argo CD has neither the key nor the secrets.** This revises ADR 0008 §2, where Argo CD decrypts
  them with a plugin. Argo CD's own documentation "strongly cautions" against that: what a plugin
  generates is cached in plain text in Argo CD's Redis, and its repo server's API hands it to
  anyone with access (confirmed: Argo CD, "Secret Management").
- The cost: a changed secret reaches the cluster only when the recipe is run, not by a merge.

## Proposals

Each can be approved or changed on its own. P1 to P7 are the rows of the table "A decision record
first" in PRD #541, in its order; P8 and P9 are new.

### P1. The tool: CloudNativePG's Barman Cloud plugin

**Proposal.** CloudNativePG with its **Barman Cloud plugin**. It saves a full copy of the database
(a base backup) on a schedule, and every change between them (the WAL, Postgres's log of
changes) as it happens. Together they restore the database as it was at any chosen moment, which
is called a point-in-time restore. They are saved to S3 storage outside the cluster.

| | Barman Cloud plugin | pgBackRest | `pg_dump` on a schedule | Velero |
|---|---|---|---|---|
| Restore to a moment | yes | yes | no: only to when a dump ran | no, not shown for Postgres |
| What it needs in the cluster | the plugin, in the operator's namespace; cert-manager, which is there | an experimental plugin, or a tool of its own beside the operator | a CronJob and a place for the files | its own server, storage plugins, and snapshots of volumes |
| Maintained | yes: v0.16.0, 2026-11-09, steady releases; part of CloudNativePG | pgBackRest yes (v2.60.2, 21 Dec); both plugins for CloudNativePG call themselves experimental | Postgres itself | yes (v1.19 docs) |
| What skali builds around it | chart values, `just status`, `just db-restore` | the same, plus whatever the plugin does not yet do | the schedule, keeping and removing files, the restore | the restore of a database from a copy of its volume, and the WAL besides |

**Why.**

- It is the operator's own way: CloudNativePG's backup page names the plugin as its object-store
  method, and the operator's built-in support for object stores, deprecated since 1.26, is removed
  in 1.32.0 (confirmed: CloudNativePG `backup.md`; plugin "Migration" page). Anything built on the
  built-in support would have to be redone at the next minor version.
- It needs CloudNativePG 1.30 or later, and the cluster has 1.31.0. cert-manager is recommended for
  the certificates between the plugin and the operator, and the cluster has it (confirmed: plugin
  "Installation").
- It is installed with a Helm chart (`cnpg/plugin-barman-cloud`), like the other shared tools, into
  the operator's namespace.
- It keeps backups by a recovery window: `retentionPolicy: "7d"` on its `ObjectStore` keeps what is
  needed to go back to any moment of the last 7 days, and removes older backups after the next one
  (confirmed: plugin "Retention").
- Backups are scheduled with a `ScheduledBackup` of `method: plugin` (confirmed: CloudNativePG
  `backup.md`).

**Not proposed.**

- **pgBackRest**: the tool itself is good and maintained, but under CloudNativePG it needs a
  plugin, and both that exist call themselves experimental. One has restored only "to the latest
  backup" so far, the other needs HTTPS storage, which a local server does not have out of the box.
- **`pg_dump` on a schedule**: no restore to a moment, so a day of changes can be lost.
  CloudNativePG says such dumps are "not suitable for business continuity". A weekly dump stays an
  extra copy, later (P7).
- **Velero**: it copies whole volumes and Kubernetes objects. It does not restore Postgres to a
  moment, and k3s's default storage (local-path) names no volume snapshots in its documentation.
  It would be a second backup system beside the operator.
- **CloudNativePG's volume snapshots**: they need a storage class that makes snapshots, which the
  local cluster does not have, and they keep no retention policy.

**To be shown** (#536): that the plugin backs up the rehearsal's database and the WAL reaches the
storage; the plugin's documentation says to check that WAL files are in the bucket before the
first backup.

### P2. The local storage: RustFS

**Proposal.** RustFS, an S3 server in one container on the developer's machine, outside the
cluster, so that `just cluster-down` keeps the backups.

**Why.** It is maintained (1.1.0, 18 Dec 2026), Apache-2.0, and one container is enough. The
plugin's documentation lists it among the stores it has tested, and has a section on it
(confirmed: plugin "Object stores").

**Against it.** It is young; 1.1.0 warns about some bulk deletes timing out, which retention uses.

**Not proposed.**

| Server | Why not |
|---|---|
| MinIO | its repo was archived on 2026-04-25 and is no longer maintained |
| Garage | its quick start says a single node "should not be used in production, as it provides no redundancy"; it needs a layout set up besides |
| SeaweedFS | an open issue in the plugin's repo reports failing backups (seen in the earlier draft; not checked again) |
| VersityGW | an open issue in the plugin's repo: removing old backups does not finish (seen in the earlier draft; not checked again) |

The plugin's documentation has two settings for servers other than Amazon's that reject its
checksums: `AWS_REQUEST_CHECKSUM_CALCULATION` and `AWS_RESPONSE_CHECKSUM_VALIDATION`, both
`when_required`. They are set only if RustFS needs them.

This is for the rehearsal only. The public server uses a hosted S3 service (ADR 0008), so changing
the local server later is cheap. It is on the same machine as the cluster: a rehearsal, **no
protection**.

**To be shown** (#534): that a pod in the cluster can write to it and read back, that other
machines cannot reach it, and that retention's deletes finish.

### P3. The name of a backup is the database's own name

**Proposal.** In the storage, a database's backups are filed under its own name (the plugin's
`serverName` parameter). Every restored or rebuilt database gets a **new** name.

**Why.** A restored database reads the old backups under the old name and writes its own under the
new one, so the old ones are never written over, and git says which name is in use.
CloudNativePG checks this itself: a database that would write where another's WAL already is stops
with "Expected empty archive". The check can be turned off by an annotation, which CloudNativePG
"strongly discourages", and skali never sets it. Its documentation advises a unique `serverName`
for every database (confirmed: CloudNativePG `recovery.md`). The name is set in the Cluster's
plugin parameters; the `serverName` field of the `ObjectStore` must stay empty (confirmed: plugin
"Usage").

**Not proposed.** A separate value for the backup's name: a second name to keep right.

**What it costs.** After a lost cluster, an empty database that comes up under the old name is
refused by that check, so it does not run. That is wanted: it is restored into a new name.

**Added 2026-12-28, decided by the developer on the PR of #20.** The check does less than this
says: with operator 1.31.0 and plugin v0.16.0, an empty database under the old name runs and
reports Ready, and only the archiving of its WAL is refused (seen in #19). So skali refuses it
itself: `just cluster-up` and `just argocd-up` do not make an empty database where the backup
storage already holds backups under that name. The way back is `just db-restore` into a new name.

**To be shown** (#536): which name the plugin uses when the parameter is left out.

### P4. The database's name is in the version file

**Proposal.** The version file of ADR 0027 §2 also names the database to use. `just deploy
<version> --database <name>` writes both.

**Why.** Version and database then change in one merge, in one file: going back past a migration is
one pull request.

**Not proposed.** A file of its own: two files that have to agree.

**What it costs.** The file holds more than a version. A release whose chart does not know the
field cannot use it: going back to a version from before it keeps the default name.

### P5. Backups are kept 7 days in the rehearsal

**Proposal.** `retentionPolicy: "7d"`: any moment of the last 7 days can be restored. A base backup
is made every night. The public server decides again.

**Why.** The rehearsal holds no data that matters, and 7 days covers a mistake noticed after a
weekend.

### P6. `just deploy` refuses a version from before backups, unless a flag confirms

**Proposal.** A release whose chart has no backups turns them off when it is deployed (ADR 0027 §7:
the values come from the release's tag). `just deploy` refuses it, and says so, unless
`--without-backups` is given.

**Why.** Backups would otherwise end without anyone noticing. A warning is easily missed in a pull
request.

**Not proposed.** Only a warning.

### P7. What of ADR 0008 §5 waits for the public server

**Proposal.** These wait: the weekly logical dumps, the copy to another place, restoring into a
local development database (`just db-restore <deployment> local`), the alert when the latest backup
is older than 36 hours, and the quarterly restore test. Versioning of stored files waits until code
stores files. Until then `just status` shows the age of the latest backup.

**Why.** There is no real data, no other place to copy to, and nothing that sends alerts yet.

**Not proposed.** Building them now, or dropping them: they stay decided in ADR 0008.

### P8. The secrets, and where `SKALI_SECRET_KEY` is kept

**Proposal.**

- One sops file per deployment in git, beside its values file, decrypted by `just secrets-apply`.
  It holds the access to the backup storage, the mail password when the deployment sets mail, and
  **`SKALI_SECRET_KEY`**, made once with `skali secret-key new`.
- The database's own password stays made in the cluster by CloudNativePG; a restored database gets
  its own.
- `SKALI_SECRET_KEY` is therefore kept in git, encrypted, and **never in the backup storage**. Its
  backup is git and the age key. A database's backup alone, or the backup storage's access alone,
  does not give the mail password away.
- A restored database is used with the same key, so the stored mail password still works. If the
  key is lost, only the mail password is lost and is typed again (ADR 0033 §2).

**Which repo holds the file.** skali's repo is public. Its sops files hold only the secrets of
skali's own deployments: the demo (test) and the rehearsal of production.

- **The secrets of a real deployment are never in skali's repo**, encrypted or not. They are in a
  private repo of that deployment's own, which does not exist yet. An encrypted file in a public
  repo stays readable by anyone who later gets the key, for as long as git keeps its history, and
  its names and comments would name the organization (AGENTS.md: nothing in skali names a
  customer).
- **`just secrets-apply <deployment>` reads the file from the repo it is run in** (`REPO_DIR`, as
  every recipe that a variant repo imports from `skali.just`), beside that deployment's values
  file. Run in skali's repo it finds only the demo's and the rehearsal's. Run in the private repo
  it finds that deployment's. It never looks in another repo, and it stops, naming the file, when
  the deployment has none.
- **The version file of ADR 0027 §2 goes with the deployment.** skali's repo keeps
  `deploy/production/version.yaml` for the rehearsal. A real deployment's version file, with its
  database's name (P4), is in its private repo, which Argo CD reads with a read-only deploy key
  (ADR 0008 §1b). So `just deploy`, and the switch to a restored database, are a merged pull
  request in that repo. Today `just deploy` refuses to run outside skali's repo; making it work in
  a deployment's own repo, and keeping that repo's values in step with the chart of the release it
  names (ADR 0027 §7), comes with the public server.
- Argo CD's deploy key reads the private repo, so it sees the encrypted file, but never the key or
  a plain secret.

**Not proposed.** Keeping the key in the cluster only: a lost cluster loses it. Keeping it with
the backups: one stolen place would hold both. A real deployment's encrypted secrets in skali's
public repo: see above.

### P9. The age key

**Proposal.**

- One age key, made once by a recipe, outside every repo, where sops looks by default
  (`~/.config/sops/age/keys.txt`, or `SOPS_AGE_KEY_FILE`), readable by its user only
  (confirmed: sops "age" docs).
- A copy is kept in the developer's password manager (ADR 0004). Without the key, git's secrets
  cannot be read, and a lost cluster cannot be rebuilt.
- Each repo names the keys its files are encrypted to in its own `.sops.yaml`. skali's public repo
  and a deployment's private repo each have one, so a private repo can be given a key that
  skali's repo never uses.
- `just setup` installs sops and age at pinned versions (sops v3.13.3, age v1.4.0) with their
  checksums checked. sops publishes a checksum file; age publishes none, so skali keeps the
  checksums itself, as it does for other tools.

**To be shown** (#534): age 1.4.0 makes post-quantum keys by default and warns on the older kind.
Whether sops 3.13.3 reads the new kind is not in its documentation; if it does not, the recipe
makes the older kind.

## Consequences

- Positive: the database can be brought back to any moment of the last 7 days, and an update with
  a migration can be taken back.
- Positive: a deployment can be rebuilt from the repo, the age key and the backup storage.
- Positive: a restore never touches the running database, and the switch is a pull request.
- Positive: skali builds no backup code; the operator's own plugin does the work.
- Positive: no plain secret is in git, in an image or in Argo CD.
- Negative: the plugin, a shared tool, is one more thing to keep updated.
- Negative: secrets reach the cluster only when the recipe is run, also after a change.
- Negative: without the age key, neither the secrets nor `SKALI_SECRET_KEY` can be read. It is kept
  in a password manager too.
- Negative: until the public server the backups are on the same machine as the database.
- Negative: going back past a migration loses what was written after the restored moment.
- Negative: a real deployment needs a private repo of its own before it has secrets, and `just
  deploy` has to learn to work there.
- Negative: Argo CD's rights have to include the plugin's kinds (`ObjectStore`, `ScheduledBackup`).
- A database made anew with `initdb` gets the locale of ADR 0026 §4. A restored one is a copy of
  the old and keeps its locale; to be shown in #536.

## Edits made in other documents (2026-12-27)

- ADR 0008: header line; notes in §2 (secrets, backup tool) and §5.
- ADR 0004: header note; a note at "Secrets".
- ADR 0026: header line; a note in §3.
- ADR 0027: header line; notes in §2 and §5.
