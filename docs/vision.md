# skali: vision

skali helps small organizations (clubs, associations, boards, small companies) get into the
LLM age without their own IT department.

## What skali offers

- **A panel:** a page of tiles. Its layout (sections, order, name and header) is part of the
  organization's build (ADR 0017). Each tile is a function, from simple functionality to full
  tools. The organization's public website is outside skali and links to it (ADR 0010).
- **Login and access** that non-technical users can handle, with roles and permissions per tile.
- **An admin interface** so the organization configures skali itself: users, groups, which
  tiles are on and who gets them, and its logo and colours (ADR 0017): five colour roles, hero,
  primary, accent, secondary and page. Each tile's own settings are on the tile's page. Who may do
  what is never hardcoded.
- **One form language:** pages are designed from the catalogue of the shared UI kit, so they
  follow the organization's colours and respond the same way
  ([ADR 0019](adr/0019-colour-roles-and-form-language.md)).
- **Context tiles:** the organization uploads what an LLM needs to know about it (documents,
  rules, templates) and lets a crawler fetch its public web pages. Serving its design
  language (logo, colours, tone of voice) as such is deferred (ADR 0017).
- **An MCP interface:** members connect their own LLM account (Claude, ChatGPT, ...) to skali and
  get the organization's context, in its language and format, with the same permissions as in the
  panel. Extended over time with more resources, tools and prompts.
- **Deployment and operations:** Kubernetes (k3s) on one machine, the same setup locally;
  deployed from git with Argo CD; backups and monitoring included (ADR 0008).

## Built for LLMs to build on

skali is also a base that coding agents (Claude Code and others) use to build and tailor projects
for each customer. That shapes how skali is made:

- **Small, consistent surface:** one small module contract (ADR 0005, ADR 0012) with one way to
  do permissions, data and routes, and shared code for what several tiles need, so an agent can follow the pattern instead of inventing one.
- **Written for agents too:** a `CLAUDE.md`/`AGENTS.md` in skali and in the project template
  with the rules, layout and commands; the tile spec (module README) doubles as the PRD template.
- **Self-describing:** `skali describe --json` lists modules, tiles, permissions, settings,
  jobs and API routes, so an agent (or the MCP interface) can see what a deployment contains.
- **Guard rails that catch mistakes:** contract tests (every route has a permission, migrations
  apply, settings validate), the boundary check, fast lint and tests behind one command interface.
- **Workflow tooling:** the skali plugin (ADR 0007) creates projects (`/init-variant`), new tiles
  (`/new-tile`) and drives PRD -> issues -> TDD implementation.

## What skali is not

- Not a finished product for one kind of organization. Domain services (match calendars, time
  registration, board workflows) are tiles, and each build lists the ones it has. A generic one can
  be in skali; what is specific to one customer is in that customer's repo
  ([ADR 0025](adr/0025-example-variants.md)).
- Not tied to one LLM vendor. The organization's members bring their own accounts; skali provides
  context and controlled access.

## How it is used

- **As a base for custom setups:** a build variant per organization that lists its tiles, kept
  in a small private repo with skali as a submodule, its deploy values and any tiles that exist
  only for it (ADR 0003, ADR 0010). The tile list and panel config start as a copy of the closest
  example variant in skali (ADR 0025).
- **Possibly as a service later:** one isolated instance (own database, own domain) per
  organization, provisioned automatically. Instance per organization keeps data separated, which
  matters for boards and member data; skali itself stays single-tenant.

## First users

- A sports club: first a panel tool for coaches and the office (likely the match calendar, ADR 0010
  §5); then its Svenskalag pages and documents as context for any LLM; later board workflow. The
  club site itself is outside skali.
- The author's company: brand material and company documents in the context tile, used from
  any LLM over MCP (switching LLM vendor without moving the content); time registration per
  customer/project; possibly LLM help with bookkeeping (assist only: prepare and suggest, the existing accounting
  software stays the ledger).
- Boards of associations in general: their documents, decisions and rules as context, their
  workflows as tiles.
