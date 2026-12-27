# ADR 0026: The first local cluster

- Status: Accepted
- Date: 2026-12-25
- Changes: ADR 0008 (§1b: what the first local cluster holds; §2: image tags; §3: no `worker`, no
  `migrate` Job, network policies later; §4: how a new version starts), ADR 0004 (cargo-chef, tags),
  ADR 0003 (no `skali worker`, tags), ADR 0001 (no `skali worker`). See "Edits made in other
  documents" at the end.
- Revised by: ADR 0027 (the tick guard of §7; what production means; Argo CD), ADR 0035 (§3:
  secrets and backups; proposed)

## Context

- skali has only run as a development setup. The first deployment work puts it in a Kubernetes
  cluster on the developer's machine (ADR 0008 §1b), and is the first of three steps: this one,
  then Argo CD, secrets and backups, then a public server.
- ADR 0008 describes the finished setup. Not all of it is needed to run skali for the first time,
  and building it showed that some of it does not work as written:
  - it has a long-running `worker`, which ADR 0018 has since decided against;
  - it runs `migrate` as a Job, and nothing orders a Job against the old version under both Helm
    and Argo CD.
- There are no backups yet, so nothing important belongs in this cluster.

## Decision

### 1. No worker: `skali tick` runs as a CronJob

- There is no long-running `worker`. ADR 0018 §2 decided this; ADR 0008 was never updated.
- The chart runs `skali tick` as a **CronJob**, daily, with the same image and database settings as
  `api`. Two scheduled ticks never overlap.

### 2. Migration runs in an init container of `api`

- `skali migrate` runs in an **init container** of the `api` pod, not in a Job.
- The pod is **replaced, not rolled**: the old version stops, the database is migrated, the new
  version starts. The order of ADR 0008 §4 stands.
- A Job cannot give that order. Run by Helm before the first install it would wait for a database
  that the same chart has not yet created; run before an update it would migrate while the old
  version still serves; as an ordinary Job nothing orders it at all. An init container gives the
  same order under Helm now and Argo CD later.
- `skali serve` still never migrates by itself and refuses a database with pending migrations.
- A failed migration keeps the new version from starting. skali is then down until it is fixed,
  which is accepted.

### 3. What the first local cluster holds

It holds k3d, Traefik, cert-manager with a local certificate authority, CloudNativePG with one
Postgres instance, and the skali chart: `site`, `api`, the tick, the database and the address.
`just cluster-up` installs it with Helm.

It waits with the rest:

| Waits | Until |
|---|---|
| Argo CD | the second deployment step, with secrets tooling and backups |
| A registry | images are loaded straight into the cluster; GHCR comes with the second step |
| Monitoring | the third step, going public |
| Network policies | the third step, going public |
| S3 storage | code keeps files there; none does |

So that Argo CD can take over without rework, the shared tools are installed apart from the skali
chart, and the chart has no install hooks, no generated random values and no look-ups in the
cluster.

(ADR 0027: Argo CD is decided there. `just cluster-up` leaves a deployment that Argo CD owns alone.
Secrets and backups get a decision record of their own.)

(ADR 0035: secrets in git with sops and age, put into the cluster by a recipe; backups by
CloudNativePG's Barman Cloud plugin to an S3 server outside the cluster, RustFS locally.)

### 4. The database's locale is always set explicitly

- The database is created with the locale **`en_US.utf8`** and the encoding **UTF-8**, as in
  development and CI.
- CloudNativePG's default is `C`. With it Swedish search breaks: capital Å, Ä and Ö are not
  lowered, so a search for `årsmöte` does not find `ÅRSMÖTE`. Sorting differs too.
- The locale is chosen when the database is created, so it has to be right from the start.

### 5. Images are built with cache mounts

- The image build uses **cache mounts** for Cargo, pnpm and the build output, not the cargo-chef
  layer caching of ADR 0004.
- cargo-chef needs the set of crates up front. A variant's program is a crate that the build
  generates from the variant file, so the build runs skali's own release build inside the image
  build instead.

### 6. Image tags follow the content of the image

- An image's tag is derived from **what is in the image**, not from a commit. Building again without
  a change gives the same tag; a changed image gets another one.
- A changed image is therefore always rolled out, also when it was built from changes that are not
  committed, and an unchanged one does not restart anything.
- This revises tag-by-commit in ADR 0008 §2 and ADR 0004, and the example `skali-club:<commit>` in
  ADR 0003.

### 7. A tick that is still running during an update: accepted as a risk

Replacing the `api` pod does not stop a tick job that is already running on the old version. It
could then use the database while the new version migrates, although two versions are never meant to
use it at once (§2). A tick can take minutes (syncs, later crawls).

This risk is accepted and written down here; nothing guards against it in the first local cluster.
The order of §2 holds for `api` only. skali is not in production until it runs under Argo CD: the
cluster holds no data that cannot be set up again, a tick runs once a day, and the risk only bites
when an update falls inside a running tick. The worst case is a failed sync or a database that is
wiped and set up again.

(Settled by ADR 0027 §4: the database lock, with a limit of 5 minutes per try. ADR 0027 §1 also
replaces what "production" means here: the environment that follows releases, not whatever runs
under Argo CD.)

**Must be settled before skali runs under Argo CD**, which is when skali is in production, with a
guard that works there (a new decision record):

- A database lock in the program (a tick holds it shared, `skali migrate` waits for it; `migrate`
  already holds an advisory lock that serializes migration runs) is the likely choice. Not now: it
  is a change in the server crate, and an update would wait until the tick ends.
- An init step in the `api` pod that waits for or deletes running tick jobs. Not now: it needs
  rights in the cluster's API and an image that can call it.
- Rejected: `just cluster-up` waiting for or stopping a running tick. Argo CD never runs
  `cluster-up`, so it would have to be solved again in the second step.

**A tick that starts during a migration:** it refuses a database with pending migrations and ends
non-zero, so it shows as a failed job and is not retried; what was due is taken by the next tick.
This stays.

## Consequences

- Positive: a deployment is `site`, `api`, a database and one daily job; there is no worker to watch.
- Positive: the same chart and the same start order work under Helm now and Argo CD later.
- Positive: Swedish search works in a deployment as in development.
- Negative: a short downtime at each update, and a failed migration leaves skali down.
- Negative: until the second step there are no backups, and until the third no monitoring and no
  network policies.
- Negative: a tag does not say which commit an image was built from.
- Negative: cache mounts stay on the machine that builds, so a fresh CI runner builds everything.
- Negative: a tick still running during an update can use the database while it migrates (§7); this
  has to be settled before skali runs under Argo CD.

## Edits made in other documents (2026-12-25)

- ADR 0008: header line; notes in §1b, §2, §3 and §4.
- ADR 0004: header note; a note at the cargo-chef and commit tag lines.
- ADR 0003: header line.
- ADR 0001: header line.
