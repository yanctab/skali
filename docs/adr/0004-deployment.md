# ADR 0004: Deployment

- Status: Accepted, partly replaced by ADR 0008
- Date: 2026-12-19

> **Partly replaced by ADR 0008 (Kubernetes as skali's one runtime).** Replaced: Docker Compose
> on the droplet, the edge Caddy, `just deploy` over SSH, pg_dump/restic backups, minimal
> monitoring, the 2 vCPU / 4 GB starting size, and creating the droplet in phase 1 (the first
> deployments are local). Still valid: hosting on DigitalOcean, region, images in GHCR, CI as just
> recipes, sops + age, environments (local/staging/prod), the server baseline for SSH and
> firewall. Replaced sections are marked in their headings.
>
> **Revised by ADR 0026:** images are built with cache mounts, not cargo-chef, and their tags follow
> their content, not the commit.
>
> **Revised by ADR 0027:** images are published by releases, not on every push; there is a test
> environment and a rehearsal of production.
>
> **Revised by ADR 0035:** secrets are decrypted on the developer's machine and put into the
> cluster as Kubernetes Secrets; Argo CD neither holds the key nor sees them.
>
> **After ADR 0010** the public site is outside skali. What this ADR says about the existing
> existing public site and its news-feed proxy therefore concerns that site's own hosting,
> not skali.

## Context

- skali runs a handful of containers per project, whatever the number of tiles (modules are
  compiled into one backend binary, ADR 0001/0003).
- No need for zero-downtime updates or several machines yet; a few seconds of downtime during an
  update is acceptable. Kubernetes must stay possible later.
- Hosting: a DigitalOcean droplet (Ubuntu), scaled up when needed. Today it serves an
  existing public site with host nginx + certbot, updated by `rsync` from a Makefile. nginx also
  proxies and caches a news feed for that site (the feed has no CORS header).
- Code on GitHub for now. Later a home NAS with a private git server (e.g. Forgejo) for work that
  should not be on GitHub, and as a place to clone/mirror to.
- Domains: `skali.yanct.com` for the platform itself; a customer first at a temporary
  subdomain, then at its own domain once DNS is switched.
- The setup is reused for other projects (ADR 0003), possibly several on the same droplet, so
  deployment is driven by configuration per project and environment, never by hand edits on a
  server.

## Decision

### Runtime: Docker Compose on the droplet (replaced by ADR 0008)

Two levels of Compose projects on the server:

1. **Edge (one per server):** a single Caddy container owning ports 80 and 443. It holds the
   certificates and routes each domain to the right project. Adding a project or a domain is
   one small config block here.
2. **One project stack per project and environment** (e.g. `skali-demo`, `club-prod`,
   `club-staging`), attached to a shared internal Docker network so the edge can reach it:

| Container | Image | Notes |
|---|---|---|
| `site` | project site image (nginx + static files) | built from `project/site` |
| `api` | project backend image | `skali serve` |
| `worker` | same backend image | `skali worker` (scheduled jobs) |
| `db` | PostgreSQL (pinned major version) | named volume; only on the project's own network |
| `migrate` | same backend image | one-off `skali migrate`, run by the deploy before `api`/`worker` start |

- Every container: health check, restart policy, memory limit, non-root where possible, logs to
  stdout. Postgres is never exposed outside its project.
- Scaling: resize the droplet (vertical) first. More droplets or Kubernetes only when one droplet
  is not enough.

### What Caddy is, and why (replaced by ADR 0008)

Caddy is a web server and reverse proxy, like nginx, whose main difference is that it gets and
renews HTTPS certificates from Let's Encrypt by itself as soon as a domain points at the server.
No certbot, no renewal cron, no separate HTTP/HTTPS config blocks. A whole site is a few lines:

```
skali.yanct.com {
    reverse_proxy /api/* skali-demo-api:8080
    reverse_proxy skali-demo-site:80
}
```

- The edge config is generated from each project's deploy settings by `just`, so nobody edits
  it on the server.
- Switching a customer to its own domain = add the domain to the project's settings, deploy,
  change DNS; Caddy fetches the certificate on the first request.
- The existing static site can be served by the same Caddy (a `file_server` block),
  replacing host nginx and certbot.
- The news-feed proxy becomes a backend job that fetches and caches the feed
  (fetch/ingest pattern), with an endpoint the site reads.

**Ingress** is the Kubernetes word for the same job: rules that send traffic for a domain/path to
a service, plus TLS. If we move to Kubernetes, the Caddy config above turns into Ingress rules and
cert-manager takes over certificates. Nothing in the application changes.

### Images: built by GitHub Actions, stored in GitHub Container Registry (GHCR)

- On every push to `main`, CI builds the images, tags them with the git commit and pushes them to
  GHCR (free with GitHub; a read-only token on the server for private images).
- The server never builds; it pulls a specific tag. Rollback = deploy the previous tag.
- Rust builds use cargo-chef layer caching; the backend image contains only the binary
  (distroless or debian-slim).
  (Revised by ADR 0026 §5 and §6: cache mounts instead of cargo-chef, and tags that follow the
  content instead of the commit.)
  (Revised by ADR 0027 §3: images are pushed by releases, not on every push to `main`.)
- **CI is not tied to GitHub:** the pipeline steps are `just` recipes (`just ci`, `just image`,
  `just push`), and the GitHub workflow only calls them. The same recipes can run in Forgejo
  Actions on the NAS, or on a laptop, with a different registry setting.

### Deploy: `just deploy` (replaced by ADR 0008)

`just deploy club-prod [<commit>]` does, over SSH:

1. Copy the generated Compose file, edge config block and decrypted environment to the server.
2. `docker compose pull`.
3. Run `migrate`; stop if it fails (the old version keeps running).
4. `docker compose up -d`, reload the edge Caddy.
5. Check `/api/readyz`; print the result.

Related recipes: `just server-bootstrap`, `just status`, `just logs`, `just rollback`,
`just admin-create`, `just db-backup`, `just db-restore`, `just secrets-edit`.

### Secrets: encrypted in git with sops + age

- Per project and environment: `deploy/<env>/secrets.enc.env`, encrypted with sops and
  an age key. Safe to commit (on GitHub or the NAS); only holders of the key can decrypt.
- `just secrets-edit prod` opens the decrypted file in an editor and re-encrypts on save.
- The deploy decrypts locally (or in CI) and copies the plain file to the server with mode 600;
  never in an image or in the repo in plain text.
  (Revised by ADR 0035 §3: a recipe decrypts them on the developer's machine and puts them into
  the cluster; not in CI, and not in Argo CD.)
- The age key is stored in a password manager and on the NAS, not only on one laptop.
- Non-secret settings: `deploy/<env>/config.env` in plain text.

### Backups: three layers (replaced by ADR 0008)

1. **DigitalOcean droplet backups** (paid add-on): whole-machine snapshots, fastest way to get
   the full server back after a disaster. Not enough alone: they can catch Postgres mid-write and
   do not allow restoring one project's database.
2. **Nightly `pg_dump` per project** by a scheduled container, kept on the droplet for 7 days.
3. **Off-site copies with restic** (encrypted, deduplicated): to DigitalOcean Spaces
   (S3-compatible object storage) now, and to the home NAS when it exists. Keep 7 daily,
   4 weekly, 6 monthly.

- `just db-restore club-prod local` restores the latest dump into a local
  database; done once before go-live and then every quarter.
- Alert if the latest successful dump is older than 36 hours.
- The home NAS also mirrors the git repositories, so code, secrets (encrypted) and database dumps
  all exist outside DigitalOcean and GitHub.

### Environments

- **local:** native `cargo run` + Postgres and Mailpit in Docker (`just db-up`); no Caddy needed.
- **staging (optional):** same droplet, own project stack, subdomain and database; mail to Mailpit
  or a test address.
- **prod:** the real domain.

### Server baseline (`just server-bootstrap`)

- Ubuntu LTS, unattended security upgrades; DigitalOcean cloud firewall (and ufw) allowing only
  22, 80, 443.
- SSH with keys only, no password login, no root login; a `deploy` user for deployments.
  Membership of the `docker` group is equivalent to root, so the deploy key is treated as an admin
  credential.
- Docker Engine + Compose plugin, log rotation for container logs, the edge Caddy stack.

### Monitoring (minimal) (replaced by ADR 0008)

- External uptime checks on each site and `/api/readyz` (DigitalOcean uptime checks or a free
  hosted checker), with mail alerts.
- Job runs and backup age visible in the admin interface; alert when a job or the backup has not
  succeeded within its expected interval.

### Path to Kubernetes (replaced by ADR 0008)

- DigitalOcean Kubernetes (DOKS) or k3s on droplets: same images and environment variables;
  `migrate` becomes a Job; Caddy becomes an Ingress controller + cert-manager; sops secrets become
  Kubernetes Secrets; Postgres either stays on a droplet or moves to DigitalOcean Managed
  PostgreSQL.
- Proven on a local k3d cluster before it is needed.

## Consequences

- Positive: one droplet serves several projects; deploys are one command, repeatable, and roll
  back by tag.
- Positive: all configuration and (encrypted) secrets are in git per project and environment,
  which is what makes reuse for other projects work; nothing depends on GitHub except the thin
  workflow file.
- Negative: single droplet = single point of failure; accepted now, mitigated by three backup
  layers and a documented rebuild (`server-bootstrap` + `deploy` + `db-restore`).
- Negative: one-time migration on the current droplet from host nginx + certbot to the edge
  Caddy, including the existing static site.
- Negative: costs: droplet backups (a percentage of the droplet price) and Spaces (fixed monthly
  fee); check current DigitalOcean pricing.

## Decided

- **A new droplet**, set up with `just server-bootstrap`; DNS moves when it works and the old
  droplet stays as a fallback until then. Created when phase 1 reaches the deploy task, not before.
- **Starting size:** 2 vCPU, 4 GB RAM, 80 GB SSD (DigitalOcean Basic), plus a 2 GB swap file.
  - Expected use: Caddy and the site ~50 MB, api + worker ~100-200 MB, Postgres 300-500 MB per
    project; 4 GB leaves room for 2-3 projects and backup jobs.
  - Images are built in CI, never on the droplet; Rust compiles would need far more RAM.
  - The minimum for one project is 1 vCPU / 2 GB; resize later in the DigitalOcean console.
- **Region:** Amsterdam or Frankfurt (closest to Sweden, inside the EU for GDPR).
- **OS:** newest Ubuntu LTS that Docker officially supports.
- **Droplet options:** SSH key at creation, droplet backups on, free monitoring agent on, IPv6 on.
- **No staging** until there is a release; the layout supports adding it later.
  (ADR 0027 §1: a test environment and a rehearsal of production run in the local cluster.)
