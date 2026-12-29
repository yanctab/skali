# ADR 0005: Tile service framework (module contract)

- Status: Accepted
- Revised by: ADR 0010 (tile folder layout, tile pages in skali's one frontend, tile settings on
  the tile's page, built-in tiles, admin interface is not a tile)
- Revised by: ADR 0011 (a permission rule bounds actions inside a granted tile and never opens a
  tile by itself; groups are the global roles)
- Revised by: ADR 0012 (the contract is the descriptor, routes and a small context; settings,
  jobs, command line, mail and files are a module's own until reused; an action belongs to a
  tile; routes are under `/api/modules/<id>`; the admin interface does not show job runs)
- Revised by: ADR 0015 (§7: a tile's on/off, visibility and order are edited on the panel's edit
  view; the panel has sections)
- Revised: 2026-12-22 (§3: a tile's icon is optional)
- Revised by: ADR 0017 (§7: section, order and visibility are set at build time, and the admin
  interface sets the look; §10: the `brand` tile is deferred)
- Revised by: ADR 0018 (§4: the context has an audit call that the module makes, there is no
  automatic entry, and the system may do every action of the module whose tick is running; §9: a
  module declares its own commands, each with a permission and run with `--as`, and one tick
  function that `skali tick` calls, instead of platform jobs, recorded runs and generated job
  commands; §1, §5 and §13: the tick is called whether tiles are on or off and names no
  permission)
- Revised by: ADR 0020 (§10: `mcp` is not a built-in tile; §11: a module declares MCP tools only,
  for now)
- Revised by: ADR 0028 (§1: which shared crates a module may depend on; §10: the fetch of a page
  and the `robots.txt` reader are shared code in skali)
- Revised by: ADR 0031 (§10: mail is shared code in skali, and the context sends it)
- Revised by: ADR 0032 (§2: the id is no translation namespace; §3: a tile's title and description
  are plain text, with other languages beside; §4: no translation function; §7: where the language
  is chosen; §12 and §13: typed text files, not Fluent files in the backend)
- Revised by: ADR 0036 (§1: a module may also depend on another module's offer crate)
- Date: 2026-12-19

## Context

A skali project is a set of tile services ("modules") on top of the platform (ADR 0003). Modules
are project-specific, but they share many traits. This ADR defines what a module is, what it
declares, what the platform gives it, and which building blocks are shared, so that a new tile
service is mostly domain code.

Test cases used to check the contract:

| Module | What it needs |
|---|---|
| `hello` (demo) | public tile, one setting, one scheduled job, one CLI command |
| time registration (assumed: customers, projects, time entries in hours per day, monthly report per customer, CSV export, several users) | logged-in tile, data per user, scoped access per customer/project, forms and lists, export |
| Match calendar | public read, coach-of-team writes (suggest a new time for a match), office decides, iCal + team page fetch/ingest jobs, settings (calendar URL, margin), custom UI |
| Board room | board-only (hidden tile), roles (member, secretary, treasurer), task phases with history, queue, mail in (IMAP fetch) and out, documents, audit |
| admin interface (platform, not a tile) | admins only; manages users, groups, which tiles are on and who gets them, jobs, audit log |
| context (built in) | admin uploads, conversion to Markdown, visibility per document, search, MCP resources/prompts |

## Decision

### 1. A module is a Rust crate with one descriptor function

- A module crate depends only on `skali-module-api` (and opt-in shared crates), never on server
  internals or on another project's code.
  (Revised by ADR 0028: the shared crates are the ones a decision record names; today
  `skali-crawling`.)
- It exposes `pub fn module() -> Module`, a declarative descriptor built with a builder. Every
  part is optional except the id:

```rust
pub fn module() -> Module {
    Module::new("matchcalendar")
        .tile(Tile::new("matchcalendar")
            .title(t!("matchcalendar.tile.title"))
            .description(t!("matchcalendar.tile.description"))
            .icon("calendar-days")                    // Lucide icon name (ADR 0001)
            .available_with("matchcalendar.match.read")
            .route("/matchcalendar"))                 // the tile's page (in the tile's frontend folder)
        .permissions([
            Permission::new("match.read", Rule::Public),
            Permission::new("reschedule.suggest", Rule::scoped("coach", "team")),
            Permission::new("reschedule.decide", Rule::role("office")),
        ])
        .scope_type(ScopeType::new("team", t!("matchcalendar.scope.team"), teams::list_for_admin))
        .migrations(skali_module_api::embed_migrations!("migrations"))   // plain data in the descriptor
        .settings::<Settings>()
        .routes(api::router)
        .job(Job::fetch_ingest("calendar.sync", jobs::fetch_calendar, jobs::ingest_calendar)
            .default_schedule("0 */6 * * *"))
        .job(Job::fetch_ingest("teams.sync", jobs::fetch_team_pages, jobs::ingest_team_pages)
            .default_schedule("30 3 * * *"))
        .cli(cli::Commands::command())
        // .mcp(mcp::capabilities)                   // optional, see section 11
}
```

- Modules are registered at compile time: `skali::run([hello::module(),
  matchcalendar::module()])`. The list is generated from the build's variant file (ADR 0010 §4).
- At startup the platform validates the set: unique ids, permission names, scope types, job ids,
  dependencies between modules, pending migrations. Errors stop the start with a clear message.
- At runtime an admin can **enable/disable** a module: disabled means routes answer 404, jobs are
  not scheduled, the tile is not shown. Data is kept.

### 2. Identity

- `id`: a stable slug (`matchcalendar`). Used as URL prefix (`/api/modules/<id>`, ADR 0012), database schema
  name, permission prefix (`<id>.<action>`), settings key, job prefix, CLI subcommand, and
  translation namespace. Never changes once deployed.
  (Revised by ADR 0032: there is no translation namespace; a module's text files are its own.)
- Version from `Cargo.toml`, shown in the admin interface.
- `depends_on([...])` for a module that uses another module's public Rust API (e.g. a future
  module reading Match calendar's teams). No hidden coupling through database tables.

### 3. Tiles

- A module has zero, one or several tiles (a background-only module has none).
- Tile: id, title and description (translation keys), an optional Lucide icon (revised
  2026-12-22), the permission that makes it *available*, the page it opens (section 7), default
  visibility when not permitted (`Locked` or `Hidden`, ADR 0002), default sort order.
  (Revised by ADR 0032: title and description are not translation keys but plain text, with other
  languages beside it.)
- Admin overrides per deployment: enabled, visibility, order, and optionally title/icon.
- The panel API computes the state per visitor: available, login required, no permission,
  hidden.

### 4. The context modules work with

All module code (HTTP handlers, jobs, CLI commands, MCP tools) receives the same `Ctx`:

| `Ctx` gives | Notes |
|---|---|
| `actor()` | who is acting: a user (web/MCP), a user given with `--as` (CLI), or the system (scheduled job). Same type everywhere, so permission checks and audit work the same in every entry point |
| `authorize(action, scope)` | the single permission check (ADR 0002); returns a typed error that becomes 401/403 in HTTP, an error in CLI and MCP |
| `db()` | a Postgres pool/transaction with `search_path` set to the module's schema |
| `settings::<S>()` | typed, validated module settings |
| `mail()` / `notify(...)` | send mail through the platform's configured SMTP, with translated templates |
| `audit(...)` | add domain details to the automatic audit entry |
| logging | plain `tracing::info!` etc.; request, actor and module are added automatically (ADR 0009) |
| `http()` | outgoing HTTP client with the platform's User-Agent, timeouts and retries |
| `jobs().enqueue(...)` | queue a job now (e.g. "refresh now" button) |
| `clock()` | current time, fake in tests |
| `t(...)` | UI texts in the deployment's language |
| `files()` | stored files in S3-compatible object storage: DigitalOcean Spaces in production, a local S3 server in development (ADR 0008) |

(Revised by ADR 0032: there is no `t(...)` and mail has no translated templates. The context gives
the language in force, and a module keeps its server texts itself.)

### 5. Permissions

- A module declares **actions** (`matchcalendar.reschedule.suggest`) with a rule:
  `Public` (read-only actions only), `LoggedIn`, `Role(name)`, `Scoped { role, scope_type }`, or
  a combination (`any_of`).
- Role names are declared by modules (`coach`, `office`, `secretary`); who has them is data,
  managed in the admin interface: the admin gives a tile and its roles to users or groups
  (ADR 0010 §6). Global roles from the platform: `admin`.
- **Scope types** are declared by the module that owns the data (`team`, `customer`), with a
  function that lists the instances so the admin interface can offer them when assigning a
  scoped role ("coach of: U12 white").
- Deny by default: a route, job trigger, CLI command or MCP tool without a declared action does
  not start; a contract test checks this.

### 6. Data

- Each module owns a **Postgres schema named after its id**; its migrations live in the crate
  (`migrations/`), are embedded in the descriptor as plain data through the module contract
  (`embed_migrations!`), so the tile does not call sqlx for them, and run with `skali migrate`.
- **Migrations only go forward** (decided 2026-12-20). No "down" migrations are written; undoing
  is a new migration or a database restore (ADR 0008 §4). A migration that has been applied
  anywhere is never edited; a change is a new migration.
- **Data outlives the tile** (decided 2026-12-20). Turning a tile off in the admin interface, or
  leaving it out of a build variant, never removes its schema or data. If the tile comes back,
  its data is there. Removing the data is a deliberate act: `skali tile purge <id>`, a platform
  command (so it also works for a tile that is no longer in the build). It asks for
  confirmation, drops the tile's schema and writes an audit entry, and it refuses a tile that
  is still turned on.
- A module may reference platform tables (users) by foreign key, never another module's tables.
  Cross-module needs go through the other module's Rust API (`depends_on`).
- Conventions: `created_at`, `created_by`, `updated_at`, `updated_by` on writable tables;
  soft states (`status = 'removed'`) instead of deletes where history matters; natural keys for
  ingested data so reruns are idempotent.

### 7. API and UI

- `routes()` returns an Axum router mounted at `/api/modules/<id>` (ADR 0012). Handlers take `Ctx` and typed
  input; OpenAPI is generated from the handlers (utoipa) and merged into `api/openapi.json`.
- **Tile pages are written by hand, per tile**, in the tile's `frontend/` folder (section 13),
  using `@skali/client` and the module's OpenAPI types. They are built into skali's one frontend
  (ADR 0010). The descriptor only names the page the tile opens.
- A tile's page covers the tile's function **and its own settings** (section 8). The settings
  form is rendered from the settings schema: the only generated forms in skali.
- **The rest of the frontend** (`skali/frontend/ui`) is:
  - **Admin interface** (not a tile): users, groups and scoped roles, tiles (turned on, who
    gets them), the look (logo, colours, background), language, audit log, recent problems.
    Turned on is edited on the panel's edit view instead (ADR 0015), which also edits who gets a
    tile; visibility and order are set at build time (ADR 0017).
  - **Login and account pages:** login, accept invitation, password reset, account page.
  - **Panel page:** the tile grid with tile states.
- The whole frontend uses one theme (skali's defaults, with the logo, colours and background an
  admin sets in the admin interface on top, ADR 0017) and the deployment's UI language.
  (Revised by ADR 0032: the panel config may give the starting language, and an admin's choice goes
  on top.)
- UI code never lives in the tile's backend crate (ADR 0001 layering).

### 8. Settings

- A Rust struct with `serde`, `schemars` and defaults; the tile's page renders the form from
  its schema and validates it (ADR 0010 §6); values are stored per module in the database.
- Secrets never go in settings; they are deployment secrets (ADR 0004).

### 9. Jobs and CLI

- `Job::new(id, handler)` for any background work; `Job::fetch_ingest(id, fetch, ingest)` for
  external data (fetch -> typed JSON -> ingest). Each job has an optional default schedule
  (cron, overridable in admin), timeout, retry policy and "never two at once".
- Every run is recorded (start, end, status, summary, actor), visible in the admin UI.
- The CLI is generated from the descriptor: `skali <module> <job> run|fetch|ingest|sync
  [--dry-run]`, plus the module's own clap subcommands. Global flags: `--as <email>` (act as a
  user, permissions apply), `--json`, `--config`.

### 10. What skali provides, and what it does not

skali stays small: structure, not domain features.

**In skali:**

- The structure: the configurable panel page hosting the tiles. A public website is outside
  skali (ADR 0010).
- Login and access (ADR 0002), the admin interface, the module contract in this ADR,
  translations, audit; jobs, mail and file storage once more than one module needs them
  (ADR 0012).
  (Revised by ADR 0031: mail is in skali. It has one mail sender, used by modules through the
  context and, in time, by the platform's own mails.)
- The **admin interface**: configures skali (users, groups, tiles, audit log). Part of
  the platform, not a tile.
- **Generic tiles** in the skali repo, included per build variant (ADR 0010 §4, §5):
  - `context`: upload and manage context documents (club or company documents, writing rules),
    converted to Markdown and indexed, with visibility per document; the main source for the
    MCP interface (ADR 0006 §4).
  - `svenskalag`: a crawler for a club's Svenskalag site; its pages become Markdown in the
    context library.
  - `brand` (deferred, ADR 0017): would serve the stored theme and the tone of voice over MCP.
    It does not own the colours or the logo.
  - `mcp`: the MCP interface (section 11), generic and extended over time.
- Deployment and operations: Kubernetes (k3s), Helm, Argo CD, logging and monitoring (ADR 0008, 0009).

**Not in skali (for now):** domain helpers such as workflows (suggest/approve), CSV/PDF export,
a general crawling library, iCal parsing or cross-module events. They live in the tile that
needs them (the `svenskalag` tile has its own crawling code). If the same helper turns up in
several tiles, it can be promoted into shared skali code later through its own ADR.

(Revised by ADR 0028: the fetch of a page and the `robots.txt` reader are shared, in
`skali-crawling`. Each module still has its own crawl.)

### 11. MCP

- The MCP interface is part of skali (endpoint, login, permission checks, audit). Its design is
  ADR 0006.
- Optional `.mcp(...)` on the descriptor: **resources** (read data/documents), **tools**
  (actions) and **prompts** (templates), each mapped to a module function and to a declared
  permission, running with the same `Ctx` and `actor()`.
- The built-in `context` module is the first MCP provider; project modules can add their own
  resources, tools and prompts in the same way.

### 12. Languages

(Revised by ADR 0032: the texts are typed text files, one per language, in the frontend of the
kit, the panel app and each tile. There are no Fluent files and no `t(...)`.)

- **Only user-facing text is translated:** panel, tiles, login pages, admin UI, tile pages
  and emails to users (invitations, password reset,
  notifications).
- **Everything else is English:** code, identifiers, API, logs, CLI output, documentation, ADRs.
- skali ships English and Swedish UI texts; each module ships its own texts in
  `locales/<lang>.ftl` (Fluent format), keyed by module id.
- **One UI language per deployment** (a setting; for example Swedish for a Swedish club). Language per user can be added
  later without changing modules, because all texts already go through `t(...)`.
- Content that users create or upload (documents, match titles, notes) is stored as written and
  never translated.

### 13. Module crate layout and testing

```
tiles/matchcalendar/
  README.md            short tile spec: purpose, permissions, data, jobs, settings, UI
  backend/
    Cargo.toml
    src/lib.rs         module() descriptor only
    src/domain/        pure logic, no I/O (e.g. conflict rules)
    src/repo.rs        sqlx queries
    src/api.rs         HTTP handlers
    src/jobs.rs        fetch / ingest
    src/cli.rs         extra CLI commands
    src/settings.rs
    locales/           en.ftl, sv.ftl (UI texts)
    migrations/
    tests/             unit + DB integration tests
    hurl/              API tests
    fixtures/          saved pages, iCal files, JSON for ingest tests
  frontend/            the tile's pages (TypeScript), built into skali's frontend
```

(Revised by ADR 0032: there is no `backend/locales/`. A tile's texts are text files in
`frontend/`.)

`tiles/` is in the skali repo for generic tiles and in a customer's repo for tiles that exist
only for that customer (ADR 0010 §3).

- `skali-testing` gives a test `Ctx`: fresh database per test, fake actor and clock, captured
  mail, recorded HTTP responses.
- Contract tests run for every module: every route/job/command/tool has a permission, the
  descriptor validates, migrations apply on an empty database, settings defaults validate.
- `just new-tile <id>` (or the skali plugin's `/new-tile` skill, ADR 0007) generates this layout, and the
  README section headings double as the tile PRD template.

## How the test cases fit

| Module | Tile | Permissions | Data | Jobs | UI |
|---|---|---|---|---|---|
| hello | public | `hello.read` Public | one table | `greeting.refresh` scheduled | one small custom page |
| time registration | logged in | `entry.write` own entries; `report.read` Scoped(`manager`, `customer`) | customers, projects, entries | none (maybe reminders) | custom pages (entries list, entry form, week view, report) |
| Match calendar | public | read Public; suggest Scoped(coach, team); decide Role(office) | teams, leaders, matches, suggestions, import runs | calendar.sync, teams.sync | custom calendar and suggestion pages |
| Board room | hidden unless board | Role(board), Role(secretary), Role(treasurer) | tasks, cases, meetings, mail | mail.fetch (IMAP) | custom pages |
| admin interface (built in, not a tile) | none | Role(admin) | platform tables | none | skali admin interface |
| context (generic tile) | given by the admin; documents public or restricted | Public / LoggedIn / Role per document | documents, assets | conversion to Markdown, indexing | tile page (upload, review, manage); MCP resources |

Domain helpers these modules need (iCal, crawling, workflows, export) are project code, not skali
(section 10).

Nothing in the test cases needs an exception to the contract; the differences are configuration
of the same parts.

## Consequences

- Positive: a new tile is a crate with a descriptor and domain code; login, permissions, admin
  forms, job scheduling, CLI, audit and API docs come from the platform.
- Positive: every entry point (HTTP, CLI, jobs, later MCP) uses the same `Ctx`, actor and
  permission check, so behaviour and audit are consistent.
- Positive: the descriptor is data, so the admin interface, the panel, the docs and the
  `/new-tile` scaffold can all be generated from it.
- Negative: every tile needs hand-written frontend pages. Accepted: tile UIs differ anyway, and
  the starter template, `/new-tile` and coding agents can scaffold them.
- Negative: the module API becomes a public interface of skali; changes need versioning and
  upgrade notes once projects depend on it.

## Open questions

- Time registration requirements are assumptions until that project is specified.

## Edits made in other documents (2026-12-26)

- By ADR 0031, in this record: header line; note in §10 that mail is in skali.
