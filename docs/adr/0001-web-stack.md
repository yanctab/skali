# ADR 0001: Web stack and layering

- Status: Accepted
- Revised by: ADR 0010 (one frontend, skali's own; the public site is outside skali)
- Revised by: ADR 0013 (the client's types are hand-written for now)
- Revised by: ADR 0026 (there is no `skali worker`; ADR 0018)
- Revised: 2026-12-22 (tile metadata and icons: the icon is optional)
- Date: 2026-12-19

## Context

We are building one platform that serves:

1. A mostly static public site. A prototype exists in an earlier project (React + TypeScript + Vite +
   Tailwind, built to static files and served by nginx).
2. A "panel": a grid of tiles, each with an icon, each opening a service. Most services need login
   and use the database.
3. Services built as modules: each module has its own logic, API routes and a CLI subcommand.
   One program runs as server, worker and CLI (`skali serve`, `skali worker`,
   `skali <module> ...`; ADR 0004, ADR 0005) and loads the same modules in every mode.

Most services are tool-like: log in, fill in a form, run a CLI tool, show or stream the result,
read and write the database. The heavy logic is on the server.

The visual design (the site, the look of the panel) must be replaceable without touching backend
logic, and backend logic must never depend on a particular frontend.

## Options considered for the UI layer

- **Rust frontend framework (Leptos, Dioxus):** one language end to end, but slower builds, WASM
  bundles, thinner UI ecosystem, and the existing prototype would have to be rewritten. Little gain
  for tool-style pages.
- **Server-rendered HTML + HTMX from Rust:** simple and fast, but it mixes presentation into the
  backend, which goes against the layering goal.
- **TypeScript frontend talking to a Rust JSON API (chosen):** reuses the prototype, has the
  largest UI ecosystem, and draws a hard line between design and logic at the HTTP API.

## Decision

### Stack

- Backend: Rust, **Axum** + Tokio + tower middleware, **PostgreSQL** with **sqlx**.
- API: JSON over HTTP, described by an **OpenAPI** spec generated from the Rust code (utoipa).
  Long-running output (CLI tools) streams over server-sent events.
- Frontend: TypeScript, React + Vite. skali has one frontend (ADR 0010).
- Auth: session cookie (HttpOnly, Secure, SameSite) issued by the backend. Same origin for
  frontend and API, so no CORS and no tokens in browser storage. How accounts and login work is
  decided in ADR 0002.
- Routing: a reverse proxy sends `/api/*` to the backend and everything else to the frontend
  (nginx serving static files). This is the Kubernetes ingress (Traefik, ADR 0008).

### One repo, three layers

> The folder layout below is refined by ADR 0003 (platform vs project folders). The three
> layers and their rules stay as written here.

```
webservice/
  backend/              Rust Cargo workspace (crate list: ADR 0003)
  api/openapi.json      generated from backend; the contract. CI fails if it is stale.
  frontend/
    client/             TS package: generated types, API client, session handling. No UI.
    ui/                 the one frontend: panel, admin interface, login/account pages; tile
                        pages come from each tile's folder (ADR 0010)
  deploy/               Helm chart / manifests
  docs/adr/
```

Layer rules:

1. **Backend owns all logic and data.** Validation, permissions, which tiles a user sees, what
   inputs a service takes: all decided by the backend and exposed through the API.
2. **`frontend/client` owns everything coupled to the backend**: types generated from
   `api/openapi.json`, request functions, login/logout/session state, SSE helpers. It is plain
   TypeScript with no framework or styling, so any frontend can use it.
3. **The frontend owns only presentation.** It renders what the API returns and calls `client`.
   It must not hardcode the list of tiles, their inputs or permission rules.
4. Everything the frontend does goes through `client`, so the frontend can be redone without
   changing the backend.

### The reference frontend

- Purpose: test and develop the backend end to end, and show the minimum a frontend must do.
  It is not the product design; it is deliberately plain.
- Pages: login, panel (tile grid), logout.
- *Revised by ADR 0005 and 0010:* there is no generic service page and no separate reference
  frontend. skali's one frontend (`frontend/ui`) is the panel, the admin interface and the
  login/account pages; each tile brings its own pages in its tile folder.
- Covered by a small end-to-end smoke test (Playwright) in CI.

### Tile metadata and icons

Each module declares its tile; the panel API returns it, filtered by the user's permissions:

- `id`, `title`, `description`, the page it opens, the permission that makes it available
  (ADR 0005 §3), sort order.
- `icon`, optional: a **semantic icon name** from the Lucide icon set (for example `"database"`,
  `"terminal"`, `"calendar"`). Lucide is already used in that prototype (`lucide-react`) and has
  packages for most frameworks. The backend sends only the name; each frontend decides how to
  draw it, so the design stays in the frontend.
- Optional `icon_url` for a custom icon that the module ships as an asset (served by the backend),
  for cases where no Lucide icon fits.
- A tile that names no icon has none. A frontend draws nothing for a missing or unknown name
  (revised 2026-12-22).

## Consequences

- Positive: hard boundary between design and logic; the designed site can be redone without
  backend changes, and the backend can be tested without any designed UI.
- Positive: one repo means an API change, the regenerated client and the reference frontend
  update in the same commit.
- Positive: Rust is used where it matters most: modules, CLI tools, backend.
- Negative: two languages and toolchains (Cargo and npm) in one repo; CI builds both.
- Negative: tile pages are written by hand per tile (no generated pages; see ADR 0005).
- The public site (the prototype above) is not part of skali (ADR 0010). It stays its own project and
  links to skali.
