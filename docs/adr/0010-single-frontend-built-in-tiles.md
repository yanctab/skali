# ADR 0010: One frontend, built-in tiles, build variants

- Status: Accepted
- Date: 2026-12-20
- Changes: ADR 0001 (frontends), ADR 0002 (who decides tile access), ADR 0003 (project layout),
  ADR 0005 (tile layout, tile UI, settings, what is in skali). See "Edits this implies" at the end.
- Revised by: ADR 0011 (grants are the gate for tile access; the demo tile is admin-only until
  granted)
- Revised by: ADR 0012 (the admin interface does not show a tile's job runs)
- Revised by: ADR 0015 (§6: a tile's on/off, section, order and visibility are edited on the
  panel)
- Revised by: ADR 0017 (§4: a variant also has a panel config; §5: the admin sets logo and
  colours, and the `brand` tile is deferred; §6: section and order are set at build time)
- Revised: 2026-12-22 (§5: the order of the first tiles; the crawler is part of the `context`
  module)
- Revised: 2026-12-22 (§5: the theme file also holds fonts)
- Revised: 2026-12-22 (§5 and Consequences: an admin can set the panel's name and welcome
  section)
- Revised by: ADR 0020 (§5: there is no `mcp` tile; the crawler gets a schedule; what the crawler
  keeps about people)
- Revised by: ADR 0023 (§5: what the `context` tiles do with documents; a section instead of a
  kind)
- Revised by: ADR 0025 (§4: the skali repo also has example variants)
- Revised by: ADR 0028 (§5: the fetch of a page and the `robots.txt` reader are shared by the
  crawlers of `context` and `teams`; the crawl itself is each module's own)
- Revised: 2026-12-28 (§4: a variant file is JSON, read with jq, not TOML)

## Context

- The earlier ADRs assumed each project has its own designed frontend (public site + tile pages)
  next to skali's admin UI. That is more than is needed, and it left open how the frontends become
  one site.
- It is not yet known what tiles will need in the long run: some may become separate services,
  some may be finished third-party apps. Designing for that now would be guessing.
- The goal now: a basic skali that runs on Kubernetes (ADR 0008), with a few useful tiles, so
  that needs show themselves in use.
- Different customers need different sets of tiles, so it must be easy to build skali variants.

## Decision

### 1. One frontend: skali's own

- skali has exactly one frontend: the **panel** (page of tiles), the **tile pages**, the
  **admin interface** and the **login/account pages**.
- A public website (for example a club site) is **outside skali**. It can link to the
  organization's skali with a button. skali does not build, host or deploy it.
- The layering rule of ADR 0001 stays: the backend owns logic and data, the frontend only
  presents, and they meet at the generated API client.

### 2. Tiles are built in; no separate services for now

- A tile is compiled into the skali program (ADR 0005). Login and permissions are shared because
  it is one program. Background work of all tiles runs in the same worker.
- No runtime-installable plugins. Rust cannot load them well, and the need is not proven.
- **Deferred, not designed now:** tiles that are their own service or a third-party app, and how
  they would share the login. Taken up in a new ADR when a real case appears. Until then skali
  never controls Kubernetes itself.

### 3. One folder per tile

Everything that belongs to a tile is in one folder, so adding or removing a tile is adding or
removing a folder:

```
tiles/
  context/
    README.md      tile spec: purpose, actions, data, jobs, settings, pages
    backend/       Rust crate with the module descriptor (ADR 0005 §13)
    frontend/      the tile's pages (TypeScript), using the generated API client
  svenskalag/
  mcp/
```

- A tile never reaches into another tile's folder. Shared code goes through the module API
  (backend) and the shared UI components (frontend).
- `just new-tile <id>` creates this folder.

### 4. Build variants: which tiles are in a build

- A **variant** is a small file listing the tiles that are compiled in:

  ```json
  { "tiles": ["context", "svenskalag", "mcp"] }
  ```

  in `variants/demo.json`. (Revised 2026-12-28: the file was TOML, `variants/demo.toml`. It is
  JSON now, read with jq, which skali already needs, so that reading it takes no other tool. A
  file still in TOML is refused with a message that says so.)

- A variant also has a **panel config**, `panel-<variant>.json`: the panel's name, header,
  sections and the order of its tiles (ADR 0017). The build checks it against the listed tiles.
  It has no users, groups or grants.
- `just build <variant>` builds the backend and the frontend with exactly those tiles. A tile
  that is not listed is not in the program at all (no code, no routes, no pages).
- The only purpose of variants is to build different skali for different customers. Inside a
  build, tiles are still turned on and off at runtime, in the panel's edit view (section 6).
- CI builds every variant in the repo, so a tile cannot break a variant unnoticed (revised by
  ADR 0029: one test variant with every tile is built in full, the others get the light checks).
- The skali repo has only generic tiles and a `demo` variant (revised by ADR 0025: and example
  variants for typical kinds of organizations). A customer's variant file, deploy
  values and any tile that exists only for that customer live in that customer's private repo
  (ADR 0003), which then holds little else.
- **Where a build happens:** a customer's skali is always built from the customer's repo. The
  build looks up each tile in the variant file in the customer's `tiles/` and in `skali/tiles/`,
  and generates the list of tiles for the program and the list of pages for the frontend. The
  skali repo itself only builds its `demo` variant (revised by ADR 0025: and its example
  variants).
- **How the build does it** (as built in the first skeleton, 2026-12-20): a tile's backend is
  the crate `tile-<id>` in `tiles/<id>/backend`, exposing `module()`. The build writes a small
  crate under `.skali/app/<variant>/` whose `main` hands the listed tiles to the server
  library, and compiles it to the program `skali`. `.skali/` is build output and is never
  committed. `just describe <variant> --json` shows what ended up in a build, and the tests
  check that it is exactly the variant's list.
- **Name clashes stop the build:** if the customer's repo and skali both have a tile with the
  same id, the build fails with a clear message. It never picks one silently.
- A customer tile uses only skali's public parts (the module API, the API client, the shared UI
  components). The dependency goes one way: the customer's repo points at skali, never the
  reverse.

### 5. The first tiles

A tile page is the **interface of that tile**, including its own configuration. It is used by
whoever has been given the tile.

**Order** (revised 2026-12-22):

1. The base: the panel, and users and groups. (The panel's layout is set at build time,
   ADR 0017.)
2. One real tile that needs no LLM. The match calendar is the likely first: coaches ask to move
   a game, the office decides, and both follow the state of the request.
3. Context and MCP, after a throwaway prototype has shown how LLM clients use them.

After step 1, skali gets only what a real tile needs. The tiles of step 3:

| Tile | What its page is for |
|---|---|
| `context` | upload documents, review the converted Markdown, set title, section and source address (revised by ADR 0023: on the Documents tab of `context-admin`; no kind, visibility or "allowed for LLM") |
| crawler (a second tile of the `context` module) | configure a crawler for a club's Svenskalag site: the site address and which parts to fetch; fetch now; see the latest runs. The pages become Markdown in the context library, marked with their source URL |
| `mcp` | the MCP endpoint at `/mcp` (ADR 0006), inside the skali program. The page shows the address to paste into an LLM client and the user's connections; its settings are on/off, anonymous access and the server description (revised by ADR 0020: there is no `mcp` tile; the endpoint and its settings are skali's) |

- **The admin sets logo and colours** (revised by ADR 0017), and a plain or image background.
  They are a platform setting, not a tile, and are stored by the platform on top of the defaults
  in the frontend's theme file (name, logo, colours, fonts; never hardcoded in pages). Fonts stay
  skali's. The panel's name and welcome section are in the variant's panel config.
- The **`brand` tile is deferred**, not dropped. If it comes back, it reads the stored theme and
  serves it over MCP with the tone of voice. Until then brand material reaches an LLM only as
  context documents of kind `brand` (ADR 0006 §4). (Revised by ADR 0023: documents have no kind,
  only a section.)
- The first crawler is specific to **Svenskalag**. What it shares with other kinds of crawlers
  (a general web crawler, other services) is pulled out into common code when the second one is
  written, not before. (Revised by ADR 0028: the second one is that of `teams`. The two share the
  fetch of a page and the `robots.txt` reader, and each has its own crawl.)
- The crawler is in the `context` module, not a module of its own (revised 2026-12-22): it
  writes to the context library, and a module does not touch another module's tables. It is
  split out if a second feature needs its data (ADR 0012 §7). Where other documents say "the
  `svenskalag` tile", read this tile.
- The crawler starts with a "fetch now" button. The pages change a few times a year, so a
  schedule is added only when it is needed (revised 2026-12-22). (Revised by ADR 0020: it gets a
  schedule now, the module's tick, as well as Crawl now.)
- The crawler follows `robots.txt`, identifies itself, waits between requests and only stores a
  page again when its text changed. It never stores player names and collects no contact
  details. (Revised by ADR 0020: it leaves out the pages that list people, by the default
  excludes, and drops contact links; public page text is stored as published.)
- Crawled pages are public web content: allowed for LLM by default, no review step by default.
  MCP always returns them with their source URL (ADR 0006 §7).
- Exploring what more MCP can do (prompts, brand-aware output, later actions) happens on top of
  these tiles, following the order in ADR 0006 §9.

### 6. Admin interface and tile pages are different things

| | Admin interface | Tile page |
|---|---|---|
| Is about | skali itself | one tile |
| Does | users and groups; the look (logo, colours, background); **who gets which tile**; audit log; recent problems | the tile's function and its own settings |
| Used by | admins | whoever has been given the tile |

- The admin interface is not a tile. Admins reach it from the panel.
- A tile's section and order are **set at build time**, in the variant's panel config, as is its
  visibility (ADR 0017).
- Whether a tile is on and who gets it **stay at runtime**: both in an edit box on the tile in the
  panel's edit view (ADR 0015), and who gets it also on the admin interface's pages for groups and
  users.
- **Tile settings live on the tile's page**, not in the admin interface. Example: the admin
  gives the `svenskalag` tile to a user; that user then sets the address and schedule on the
  tile's page.
- The admin gives a tile to individual users or to groups (for example "board"), and marks a
  tile as public or for all logged-in users where that fits.
- A visitor who is not logged in sees public tiles as usable and the others as locked or hidden
  (per tile, as in ADR 0002), with a login button.
- A tile's code still declares its actions (ADR 0005 §5). Who has them is data set by the admin.

## Consequences

- Positive: one frontend to build, theme and test.
- Positive: the first version has no moving parts beyond site, api, worker and database.
- Positive: a tile is one folder and one line in a variant file; easy to see what a customer's
  build contains.
- Positive: Svenskalag crawler + context + MCP give a useful result early: any LLM can use the
  organization's material.
- Negative: a different set of tiles means a different build and image per variant.
- Negative: a tile that should be a separate service or a finished app has to wait for the
  deferred ADR.
- Negative: skali's frontend is the only look. An organization can set its logo, colours and
  background (ADR 0017), not a different design or other fonts.

## Edits made in other documents (2026-12-20)

- `vision.md`: "web presence with a panel" becomes the panel only; the public site is outside.
- ADR 0001: remove `frontend/site` and "any framework"; one frontend.
- ADR 0002: the admin gives tiles to users and groups; the admin interface is not a tile.
- ADR 0003: layout gets `tiles/` and `variants/`; remove `project/site` and `project/modules`;
  the customer repo holds the variant file, deploy values and customer-only tiles; branding comes
  from a later `brand` tile, not project config.
- ADR 0005: §13 layout becomes the tile folder above; §7 tile pages live in the tile folder;
  §7/§8 tile settings are edited on the tile's page; §10 `svenskalag` and `mcp` join
  the built-in tiles (`brand` later) and `admin` is no longer a module with a tile.
- ADR 0006: the crawler is a second source for the context library.
  (ADR 0020 has since revised §5: there is no `mcp` tile, the crawler gets a schedule, and what it
  keeps about people is worded anew.)
