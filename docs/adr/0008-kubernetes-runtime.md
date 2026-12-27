# ADR 0008: Kubernetes as skali's one runtime

- Status: Accepted
- Date: 2026-12-19
- Changes: ADR 0004 (runtime, edge, deploy, backups, monitoring, droplet size). What ADR 0004 says
  about hosting, region, images in GHCR, CI as just recipes and sops + age stays.
- Revised by: ADR 0026 (the first local cluster; no `worker`; migration in an init container, not a
  Job; image tags follow the content), ADR 0027 (releases and a version file; going back past a
  migration needs a restore), ADR 0035 (§2: Argo CD does not decrypt secrets, and the backup tool;
  §5: what is built now and what waits; proposed)

## Context

- How a skali deployment runs and is operated is part of skali, not of each project. skali should
  pick one set of tools and commit to it, so projects and coding agents never choose again.
- ADR 0004 chose Docker Compose now with Kubernetes "later". Two runtimes means two sets of
  templates, docs and recipes, and the later move is a migration.
- Expected load is small: one machine is likely enough for years. Running across several machines
  is not expected, but not ruled out (skali as a service with one instance per organization).
- skali is not microservices: tiles are modules in one backend binary (ADR 0003/0005). A
  deployment is a handful of containers (site, api, worker, database, migrate). What may grow is
  the number of **deployments** (projects, organizations, environments) and **third-party apps**
  next to them (Nextcloud, Grafana, an identity provider), which all ship Kubernetes packages.
- Wanted: Argo CD to see and drive what is installed; Grafana for monitoring.
- Self-hosting matters: DigitalOcean now, a home NAS or server later.
- The first deployments run **locally**, on the developer's own machine, which has enough resources to
  try the full stack (Argo CD, Grafana and all) before anything is public.

## Decision

### 0. One organization per deployment (single tenant)

- Confirmed 2026-12-20. Each skali deployment serves exactly one organization. There is no
  `tenant_id` in the data model and no row-level separation between organizations.
- "skali as a service" (vision.md) means one isolated deployment per organization: its own
  namespace, database and domain, provisioned from the same Helm chart. Separate databases keep
  board and member data apart by construction.

### 1. Kubernetes everywhere, starting as one machine

- **k3s** (a small, certified Kubernetes distribution) on one droplet. The same setup runs on a
  NAS or home server, and locally as **k3d** (k3s in Docker) for testing the full stack.
- More machines later = join more k3s nodes, or move to DigitalOcean's managed Kubernetes; the
  manifests do not change.
- Docker Compose is not a supported production runtime. It stays only for the local development
  loop (Postgres, Mailpit and object storage in containers, the backend with `cargo run`,
  ADR 0004 "Environments"); daily development needs no Kubernetes.

### 1b. Environments, in order

1. **Local cluster first:** `just cluster-up` creates a k3d cluster on the developer's machine and
   installs everything (Traefik, cert-manager, Argo CD, CloudNativePG, monitoring, a local
   registry and S3 server), then the skali demo through Argo CD. `just cluster-down` removes it.
   The same bootstrap recipe targets a real k3s machine later, so what is tested locally is what
   runs in production.
   - HTTPS locally: a local certificate authority in cert-manager (trusted once on the machine)
     and hostnames under `*.localhost`; no public DNS needed.
   - Argo CD reads the git repos from GitHub, locally as in production (confirmed 2026-12-20).
     The public skali repo needs no key; each private customer repo gets a read-only deploy key.
     Testing a deployment change locally therefore means pushing it, for example on a branch;
     day-to-day coding does not use the cluster.
   - Claude Code on the same machine can use `/mcp` directly. Claude or ChatGPT on the web call
     from the provider's servers, so testing them against a local cluster needs a temporary
     tunnel to a public HTTPS address (for example Cloudflare Tunnel or Tailscale Funnel), only
     while testing.
2. **Public:** when the first project goes live, the same bootstrap on a droplet (or a home
   server reachable from the internet); Let's Encrypt certificates, Spaces for files and
   backups. The droplet is created then, not before.

(ADR 0026 §3: the first local cluster holds only part of this, installed with Helm; Argo CD,
monitoring, a registry and S3 storage come later.)

(ADR 0027: `just argocd-up` adds Argo CD. Test images are built locally and loaded into the cluster,
without a local registry.)

### 2. The tool set

| Need | Tool | Replaces (ADR 0004) |
|---|---|---|
| Kubernetes | k3s (prod), k3d (local) | Docker Compose on the droplet |
| Traffic and HTTPS | Traefik (bundled with k3s) as ingress + **cert-manager** (Let's Encrypt) | edge Caddy |
| Packaging | one **Helm chart** `skali` in the skali repo; each project has a values file per environment | generated Compose files |
| Deploying | **Argo CD**: watches the project repos and keeps the cluster equal to git; web UI shows every app, its version and health | `just deploy` over SSH |
| Database | **CloudNativePG** operator: Postgres per deployment, continuous backup to object storage with point-in-time restore | Postgres container + pg_dump |
| Files | S3-compatible object storage: DigitalOcean Spaces in prod, a local S3 server in dev (ADR 0005 `files()`) | local disk |
| Secrets | sops + age stays; Argo CD decrypts with the age key (a sops plugin such as KSOPS) | decrypt and copy over SSH |
| Monitoring | **Grafana** with Prometheus-compatible metrics and alerts by mail; **Loki** for logs added later (logging itself: ADR 0009); one shared stack per cluster | uptime checks only |
| Images | GHCR, tagged by commit (unchanged; revised by ADR 0026 §6: the tag follows the content) | |

(Revised by ADR 0027 §2 and §3: a release has a version number, and a deployment names its images by
digest.)

Exact plugin and chart choices (which sops plugin, which metrics database) are checked when
building; the categories above are the commitment.

(Revised by ADR 0035 §3: Argo CD does not decrypt secrets; they are decrypted on the developer's
machine and put into the cluster. Its P1: the backups are made by CloudNativePG's Barman Cloud
plugin.)

### 3. How a deployment looks

- One **namespace** per deployment (`club-prod`, `skali-demo`, ...) with: `site`, `api`,
  `worker` (Deployments), a `migrate` Job that runs before a new version starts, a CloudNativePG
  cluster, an Ingress for its domains, network policies so only `api` and `worker` reach the
  database.
  (Revised by ADR 0026: there is no `worker`, `skali tick` runs as a CronJob (§1); `migrate` runs in
  an init container of `api`, not in a Job (§2); network policies come later (§3).)
- Shared per cluster: Traefik, cert-manager, Argo CD, CloudNativePG operator, monitoring.
- Third-party apps (for example Nextcloud) are added as Argo CD apps from their upstream Helm
  charts, in their own namespace.
- Many organizations (skali as a service): an Argo CD ApplicationSet creates one deployment per
  entry in a list; adding an organization is one entry in git.

### 4. The flow from commit to running

1. CI (just recipes, ADR 0004) tests, builds images, pushes them to GHCR.
2. A new version is a commit that changes the image tag in the project's values file (by CI or
   `just release prod`).
3. Argo CD sees the change, stops the old `api` and `worker`, runs `migrate`, then starts the new
   version. This means **a short downtime (seconds) at each update**, accepted (decided
   2026-12-20). The old and the new version never run against the database at the same time, so
   migrations need not be compatible with the previous version. (Revised by ADR 0026: no `worker`,
   and `migrate` is an init container of the new `api` pod (§2). A tick that is still running is
   taken up in §7.)
4. Rollback:
   - a version without a migration, or with one the old version can live with: revert that
     commit (or one click in Argo CD);
   - a version whose migration removed or changed data the old version needs: restore the
     database to the time before the update (CloudNativePG point-in-time restore, section 5),
     then revert the commit.
   (Corrected by ADR 0027 §5: after any migration, also one the old version could live with, going
   back needs a restored database, because `skali migrate` refuses the newer one. Revised by ADR
   0027 §2 and §3: after a release, a person opens a pull request that changes the version file,
   and merging it is what deploys.)
5. Updates without downtime can be introduced later as a rule for how new migrations are written
   (each one compatible with the previous version, removals in two steps). Nothing has to be
   rebuilt for that.

No SSH access is needed to deploy. `just` keeps the human/agent interface: `just release`,
`just status`, `just logs`, `just db-restore`, `just secrets-edit`, `just cluster-bootstrap`.

### 5. Backups

- Database: CloudNativePG writes base backups and WAL continuously to Spaces (point-in-time
  restore); weekly logical dumps as an extra copy.
- Files: in Spaces with versioning on.
- Off-site: a nightly copy of both (rclone/restic) to the home NAS when it exists.
- Cluster state is in git (Argo CD); rebuild = `just cluster-bootstrap` + Argo CD sync + restore.
- `just db-restore <deployment> local` and a quarterly restore test stay; alert when the latest backup
  is older than 36 hours.

(Revised by ADR 0035: a restore makes a new database, and the switch is a merge (§2). Its P7: the
weekly dumps, the copy to another place, the restore into a local database, the alert and the
quarterly test wait for the public server; until then `just status` shows the backup's age.)

### 6. Monitoring

- The backend exposes `/metrics` (requests, errors, latency, job runs, MCP calls) and logs JSON
  lines as described in ADR 0009.
- Grafana dashboards shipped with skali (platform, per deployment, database, jobs); alerts by mail
  for: site or API down, errors up, job or backup overdue, disk or memory nearly full.
- An external uptime check stays (a cluster cannot report its own death).
- Grafana and Argo CD are reached only by admins (behind login, not public).

### 7. Machine size

Locally: the cluster needs about 4 GB of free RAM for the shared tools plus the demo. For the
public machine later: the shared tools take memory of their own: k3s ~0.5-1 GB, Argo CD ~0.5 GB, monitoring
~1-1.5 GB. Starting size becomes **4 vCPU / 8 GB** (instead of 2 vCPU / 4 GB), which leaves room
for 3-5 deployments. Check current DigitalOcean prices.

### 8. What projects and agents see

- A project never writes Kubernetes YAML: it fills in the values file (domains, sizes, secrets)
  and the variant file that lists its tiles (ADR 0010 §4). The skali chart and `/init-variant` do
  the rest.
- `skali describe --json` and the chart's values schema tell agents what can be set.

## Consequences

- Positive: one runtime, one set of docs and recipes; no migration later.
- Positive: rollback by git revert (plus a database restore after a destructive migration),
  everything visible in Argo CD.
- Negative: a few seconds of downtime at each update.
- Positive: adding a deployment, an organization or a third-party app is a git change.
- Positive: real monitoring and point-in-time database restore from the start.
- Negative: much more to learn than Compose (Kubernetes, Helm, Argo CD, operators). skali hides
  most of it behind the chart and just recipes, but whoever runs the cluster must understand it.
- Negative: higher base cost (8 GB machine) and more moving parts to keep updated (k3s, Argo CD,
  operators, charts).
- Negative: a single machine is still a single point of failure; Kubernetes does not change that
  until a second node is added.

## Open questions

- None for now. The cost question is postponed: the first runs are local, and the size of the
  public machine is decided when the first project goes live.
