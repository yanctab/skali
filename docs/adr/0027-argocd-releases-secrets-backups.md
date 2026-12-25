# ADR 0027: Argo CD, releases, secrets and backups

- Status: Proposed
- Date: 2026-12-25
- Changes: ADR 0008 (§1b: images and S3 storage locally; §2: who decrypts secrets, image tags; §4:
  how a new version starts and going back; §5: what waits), ADR 0026 (§7: the tick guard and what
  production means), ADR 0004 (images, secrets, environments). See "Edits made in other documents"
  at the end.

The points under [Proposals](#proposals) are not settled. Setting the status to Accepted approves
them as they then read.

## Context

- This is the second of three deployment steps. In the first, skali runs in a cluster on the
  developer's machine (ADR 0026). In the third it gets a public server.
- Three things are missing: a way to try a change as it would run, releases, and backups.
- Argo CD is a program in the cluster that keeps what runs equal to what a git repo says. It
  installs skali from the **Helm chart**, the package in `deploy/chart`, filled in with **values**
  such as the address and the images.
- Until there is a public server, no deployment holds real data.

## Decision

### 1. Two environments under Argo CD

| | Test | Production, rehearsed |
|---|---|---|
| Deployment | `skali-demo` | `skali-demo-production` |
| Address | `https://skali-demo.localhost` | `https://skali-demo-production.localhost` |
| Follows | the `test` branch | the version file on `main` |
| Images | built on the developer's machine and loaded into the cluster | released to GHCR, GitHub's image registry |
| Backed up | no | yes |

- **Production means the environment that follows releases.** This replaces ADR 0026 §7, where it
  is whatever runs under Argo CD: test does too.
- **`test` is a disposable branch.** It is rebuilt from `main`, with or without pull requests on
  top, and never merged into `main`.

### 2. A version file, and no production branch

- One file on `main`, the **version file**, names what production runs: a release by its tag, and
  both images by **digest**, a fingerprint of the content that cannot point to anything else later.
  The chart comes from the same tag.
- A release opens a pull request that changes this file. **Merging it is what deploys.** Going to
  another release, older ones too, is the same kind of pull request.
- Not chosen: a production branch. It would be a second branch that drifts from `main`.

### 3. Releases

- A release is made only after CI has passed on `main` for that commit, and only when what runs has
  changed.
- Several quick merges give **one** release, for the newest. It includes what was skipped, also in
  its list of changes.
- Numbers follow the commit types: `fix` raises the last, `feat` the middle. A breaking change also
  raises the middle until 1.0. A commit without a type, and `chore` or `refactor` that change what
  runs, raise the last.
- What is released is the `demo` variant, as public images.

### 4. An update waits for a running tick

This is the guard that ADR 0026 §7 asks for.

- A tick holds a shared **lock** in the database while it runs: a mark that lets other ticks run
  but makes `skali migrate` wait.
- `skali migrate` waits at most **5 minutes per try**, then fails. Kubernetes tries again, so skali
  is **down until the tick ends**. This is accepted.
- A tick that starts during a migration ends without doing any work, as today.
- The guard works only when both the old and the new version have it.

### 5. Going back past a migration always means a restore

- `skali migrate` refuses a database that has a migration the build does not know. Going back past
  a migration, harmless or not, therefore needs a database restored to before it.
- The version and the database change **in the same merge**.
- This corrects ADR 0008 §4, which allows a plain revert after a migration that the old version
  can live with. A plain revert is enough only when no migration lies between.

### 6. Secrets stay away from Argo CD

- Secrets are in git, encrypted with **sops** and **age** (a tool that encrypts the values in a
  file, and the key pair it uses, ADR 0004).
- They are decrypted **on the developer's machine**, which puts them into the cluster. Argo CD has
  neither the key nor the secrets.
- This revises ADR 0008 §2, where Argo CD decrypts them. Argo CD's documentation advises against
  that: it keeps what it generates in plain text in its cache.

### 7. Backups

- CloudNativePG, which runs the database, makes them through its **Barman Cloud plugin**: full
  copies (base backups) and a continuous log of every change (WAL). Together they can restore the
  database as it was at a chosen moment.
- They go to **S3 storage** (a web service for files, as Amazon's S3) **outside the cluster**, so
  that deleting the cluster keeps them. A local one is on the same machine: a rehearsal, not
  protection.
- A restore makes a **new** database. The old one is kept until it is removed on purpose.

## Proposals

Each can be approved or changed on its own. Facts were checked on 2026-12-25; "to be shown" names
the issue that has to try it.

### P1. Argo CD follows the version file with an ApplicationSet

**Proposal.** In Argo CD, one **Application** is one deployment: where in git to read, and where to
install. An **ApplicationSet** writes Applications from a template. Its "git file generator" reads
fields from a YAML or JSON file in a repo, and looks for changes every 3 minutes by default. It
reads the version file, and never deletes a deployment:

- `applicationsSync: create-update` stops it from deleting an Application. (`create-only` would
  also block updates, which are needed.)
- `preserveResourcesOnDeletion: true` keeps what was installed when an Application goes away all
  the same. This matters because the first setting does not help when the ApplicationSet itself is
  deleted.
- The database is also marked as never to be removed by Argo CD.

**Why.** The version file stays a short file of plain facts.

**Not proposed.** An Application that holds another Application. It is another common way, but the
file that a version pull request changes would then be a piece of Argo CD's own configuration.

**To be shown** (#531): the documentation does not say outright that the revision to read (the tag)
and the chart's values can be filled in from the file's fields.

### P2. Production's other values come from the release tag

**Proposal.** The values that are not in the version file, such as the address and whether backups
are on, are read from the release tag, like the chart.

**Why.** Chart and values always fit. The chart refuses values it does not know, so a new value on
`main` would otherwise reach an older chart and stop production's updates. Nothing changes in
production without a merged version pull request.

**Not proposed.** A values file on `main`, followed at once. A setting could then be changed
without a release.

**What it costs.** A change to a setting of production needs a release. Going back to an older
release also goes back to its settings: one from before backups has them off.

### P3. The database's name is in the version file

**Proposal.** The version file also names the database to use.

**Why.** Version and database then change in one merge (§5), in one file.

**Not proposed.** A file of its own: two files that have to agree.

**What it costs.** The file holds more than a version. Once it names a database, a release whose
chart does not know that field cannot be deployed.

### P4. A backup is filed under the database's own name

**Proposal.** In the storage, backups are filed under the database's name (the plugin's
`serverName`). Every restored or rebuilt database gets a new name.

**Why.** A restored database reads the old backups by their name and writes under its own, so the
old ones are never written over, and git says which name is in use. CloudNativePG refuses to write
where another database's backups already are.

**Not proposed.** A separate value for the backup's name: a second name to keep right.

**What it costs.** After the cluster is lost, the empty database that comes up under the old name
is not backed up. It has to be restored into a new name, or given one.

**To be shown** (#536): the plugin's documentation does not say outright that a new database which
writes to the same storage needs a new name. It does say that a restored database does not back up
its log until that is set up for it.

### P5. The local S3 server is RustFS

**Proposal.** RustFS, in one container outside the cluster.

**Why.** It meets the need: maintained, small, one container. Apache-2.0 licence, 1.0 in September
2026 and 1.1.0 on 2026-12-18. The plugin's documentation has a section on it, and the plugin's
repo keeps a RustFS version up to date (plugin v0.16.0, 2026-11-09).

**Against it.** It is young.

**Not proposed.**

| Server | Why not |
|---|---|
| SeaweedFS (Apache-2.0, since 2014, very active) | An open issue in the plugin's repo (#679) reports failing backups; a later comment could not reproduce it with newer versions. More parts than one folder needs |
| VersityGW (Apache-2.0, small, serves a plain folder, calls itself production-ready) | An open issue in the plugin's repo (#1044): removing old backups never finishes on that folder storage |
| Garage (AGPL-3.0, light) | Needs a config file and a layout, and its quick start says not to use a single node in production |
| MinIO | Its repo was archived in 2026 |

For servers other than Amazon's, the plugin's documentation has two settings that limit its use of
checksums: `AWS_REQUEST_CHECKSUM_CALCULATION` and `AWS_RESPONSE_CHECKSUM_VALIDATION`, both set to
`when_required`.

This choice is for the rehearsal only. A public server uses a hosted S3 service (ADR 0008), so
changing the local server later is cheap.

**To be shown** (#534, #536, #537): that the pod can write to it, and that a restore works.

### P6. What of ADR 0008 §5 waits for the public server

This question is not in the issue (#524).

**Proposal.** These wait: the weekly logical dumps, the copy to another place, restoring into the
local development database (`just db-restore <deployment> local`), the quarterly restore test and
the alert after 36 hours. Versioning of stored files waits until code stores files. Until then
`just status` shows the age of the latest backup.

**Why.** There is no real data yet, no other place to copy to and nothing that sends alerts.

**Not proposed.** Building them now; or dropping them: they stay decided in ADR 0008.

## Consequences

- Positive: a change can be run before it is merged, and production changes only by a merge that
  git records.
- Positive: a deployment can be rebuilt from the repo, the age key and the backup storage.
- Positive: the old and the new version never use the database at once.
- Negative: a long tick keeps skali down during an update.
- Negative: going back past a migration loses what was written after the restored moment.
- Negative: without the age key the secrets cannot be read. It is kept in a password manager too
  (ADR 0004).
- Negative: secrets are put into the cluster by hand, also after a change to them.
- Negative: two environments and Argo CD need more memory than the first cluster.
- Negative: until the third step the backups are on the same machine as the database.

## Edits made in other documents (2026-12-25)

- ADR 0008: header line; notes in §1b, §2, §4 and §5.
- ADR 0026: header line; notes in §3 and §7.
- ADR 0004: header note; notes at "Images", "Secrets" and "Decided".
