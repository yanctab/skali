# ADR 0003: Reusable platform (skali), project-specific content

- Status: Accepted
- Revised by: ADR 0010 (tile folders, build variants, no project site, branding from the `brand`
  tile)
- Revised by: ADR 0017 (the admin sets logo and colours, so branding no longer waits for a `brand`
  tile, which is deferred; the panel's name and layout are in the variant's panel config)
- Revised by: ADR 0025 (example variants beside the demo; where a tile starts and when it moves)
- Revised by: ADR 0026 (there is no `skali worker`; image tags follow the content, not the commit)
- Revised by: ADR 0033 (the SMTP settings may also be stored by an admin)
- Date: 2026-12-19 (revised: separate repos, skali as submodule)

## Context

The stack is meant to be reused: get it working once, then start new projects on the same base
and add only what each project needs: its static website, its tiles/modules, its branding and
its configuration. Known first projects: a sports club (panel tools) and a time registration
service (register time per project/customer). skali itself is developed in public; projects are
private.

So the code must separate:

- **Platform:** what every project gets: backend core, login and access (ADR 0002), admin
  interface, panel and tile API, job framework, mail, module contract, `frontend/client`,
  skali UI (admin, login, default panel), deployment templates, recipes.
- **Project:** what is specific to one user or club: which tiles are in its build (the
  variant), tiles that exist only for it (ADR 0025 §4 says which these are; a match calendar was
  the example here, but a generic one is in skali), domain, mail sender, settings, seed data. A public
  website is outside skali (ADR 0010).

## Options

1. **Template repo** (copy and adapt per project, e.g. with cargo-generate). Quick to start,
   but each copy drifts; platform fixes (especially security fixes) must be copied by hand into
   every project.
2. **Platform as versioned packages** (Rust crates, an npm package for the client, deployment
   templates), each project a thin repo that depends on a platform version. Updates are a
   version bump; more release work.
3. **One repo with a hard internal boundary.** Simple, but a public skali repo would then
   publish every project's code and configuration.
4. **Separate repos, skali included in each project as a git submodule.** Same folder layout
   as option 3 inside each project repo; skali stays public, projects stay private.

## Decision

**Separate repos (option 4).** The platform is called **skali**.

- **`skali` repo (public, `https://github.com/yanctab/skali`):** the platform plus a demo project
  (`examples/demo`, with the `hello` module), deployed at `skali.yanct.com`. The demo is also the
  starting point for the project template (revised by ADR 0025: a project starts from the example
  variant closest to it). Nothing project-specific.
- **One private repo per project** (e.g. `club`, the time registration project): skali is a
  git submodule pinned to a release tag; updating skali = moving the submodule to a newer tag.
  Fixes to skali found while working in a project are made in the submodule and pushed to skali.
- **License: Apache-2.0** for the skali repo (`LICENSE` + `NOTICE` at the root; decided
  2026-12-19). Permissive: projects built on skali may stay private and closed, and the license
  includes an explicit patent grant. Project repos are not affected and need no license of their
  own unless published.
- Later, projects may consume skali as published packages (crates, npm) instead of a submodule;
  not needed now.

Order of work:

1. Build the skali basics first (core, login, admin, panel, jobs, mail, client, frontend,
   deployment, recipes) with the demo variant.
2. When the basics work, **wrap skali up** before building project-specific modules:
   versioned release (v0.1), documentation for "start a new project" and "add a module",
   a starter project template, and the boundary checks in CI.
3. Then build the projects on top of that release.

### Layout

In the `skali` repo:

```
backend/              crates: core, auth, admin, panel, jobs, mail, module-api, testing,
                      server (library)
api/openapi.json      generated from the backend (ADR 0001)
frontend/client/      TS API client, session handling (no UI)
frontend/ui/          the one frontend: panel, admin interface, login/account pages
tiles/<id>/           one folder per generic tile: README.md, backend/, frontend/ (ADR 0010 §3)
variants/demo.json    the tiles in the demo build (ADR 0010 §4); example variants beside it
                      (ADR 0025)
deploy/               the skali Helm chart and cluster bootstrap (ADR 0008)
skali.just            generic recipes, imported by the project justfile
scripts/              the scripts the recipes call
examples/demo/        config and deploy values of the demo deployment
docs/
```

In each project repo:

```
skali/                git submodule -> skali repo, pinned to a tag
variants/<name>.json  the tiles in this customer's build (ADR 0010 §4)
tiles/<id>/           tiles that exist only for this customer (often none)
config/               example env files, seed data
deploy/               values for the templates (domain, sizes)
justfile              imports skali/skali.just, adds project recipes
docs/
```

- Choosing tiles for a customer is listing them in the variant file; `just build <variant>`
  builds the program and the frontend with exactly those. The list of tiles handed to
  `skali::run([...])` is generated from the variant file, never edited by hand. Inside a build,
  tiles are turned on and off in the panel's edit view (ADR 0015).
- Generic tiles useful to many customers (context, svenskalag, mcp; `brand` is deferred,
  ADR 0017) live in the skali repo; tiles for one customer live in that customer's repo. Such a tile can move to skali
  later if it turns out to be useful elsewhere. (ADR 0025 §4 says where a tile starts, and
  when one moves out of skali.)

### Command interface: just (decided 2026-12-19)

- **just is the only command interface**, for people, CI and coding agents. No Makefile.
- **The program is always called `skali`** (decided 2026-12-20), whatever the build variant
  (ADR 0010 §4). It runs as server, worker and CLI: `skali serve`, `skali worker`,
  `skali migrate`, `skali <module> <command>`. Which variant a build is shows in the image name
  (for example `skali-club:<commit>`) and in `skali describe --json`.
- Recipes are thin: each one calls the skali binary (`skali <module> <command>`, `migrate`, ...)
  or a script in `scripts/`. The logic lives in the binary or the script, so anything can also be
  run without just, and CI only calls recipes (ADR 0004).
- **Recipe arguments are positional** (decided 2026-12-20): `just logs club-prod`, never
  `just logs deployment=club-prod`. just passes `name=value` after a recipe name through as
  literal text. The first argument is what the recipe acts on (a deployment such as `club-prod`,
  an environment, a variant, a tile id); further options are flags that the recipe hands to its
  script, such as `--since 1h`.
- Every recipe has a one-line doc comment, so `just --list` explains the project, and
  `just --dump --dump-format json` gives agents a machine-readable list. Agent docs
  (`CLAUDE.md`/`AGENTS.md`) point to these instead of repeating commands.
- Fixed recipe names that every skali project has (the contract tools rely on): `setup`, `dev`,
  `build`, `lint`, `test`, `package`, `docs`, `release`, `new-tile`. They come from
  `skali.just`; a project adds its own recipes in its `justfile` and may override these.
  (`deploy` was on this list; deploying is now done by Argo CD, ADR 0008 §4.)
- Coding agents get these recipes through the skali plugin, which lives in its own repo
  (`skali-claude-plugin`, ADR 0007) and is made outside the skali project.

### Boundary rules

- Nothing in the skali repo may mention a specific project: no names, domains, addresses,
  colours or texts. CI checks this with a simple search for project-specific words.
  The words to search for are themselves customer names, so the list is not in the repo: it
  comes from a CI secret (`SKALI_BOUNDARY_WORDS`) or, locally, from the user's list
  `~/.config/skali/boundary-words` (or under `XDG_CONFIG_HOME`), which every clone and worktree
  reads. A checkout's untracked file `.boundary-words` is a second source. Without a list the
  check is skipped and says so.
- **This includes the documentation** (decided 2026-12-20). The ADRs and `vision.md` belong to
  the skali repo and use neutral examples (a club, `club-prod`, `admin@example.org`, a "match
  calendar" tile). Everything about one customer (its decisions, inventories, tile specs, names)
  lives in that customer's repo.
- `skali/` never depends on `project/`; only the other way round.
- Everything a project needs to change is configuration or a tile, never an edit
  inside `skali/`. If a project needs an edit there, the platform gets a new extension point
  instead.

### Configuration

- **Deployment settings and secrets** (environment variables / secret files): database URL,
  public base URL, SMTP host, port, TLS mode, username, password, sender address and name,
  session and cookie settings, bootstrap admin email. (Revised by ADR 0033: the SMTP settings may
  instead be stored by an admin on the General page, with the password encrypted by the
  deployment's key, `SKALI_SECRET_KEY`, which is itself a deployment secret.)
- **Club/user settings** (database, edited in the browser): contact details, tiles on or off,
  module settings, job schedules, users and roles, and the look.
- **Panel config** (a file per variant, read at build time): the panel's name, header, sections
  and order (ADR 0017).
- **Branding:** the frontend's theme file holds skali's defaults. An admin sets logo, colours and
  background on top of them (ADR 0017); fonts stay skali's. The `brand` tile is deferred.
- Mail: `skali mail test --to <address>` checks the SMTP settings; in development all mail goes
  to a local Mailpit container (catches mail and shows it in a web page), so nothing real is sent.

## Consequences

- Positive: one place to fix platform bugs; new projects start with login, admin, panel, jobs and
  deployment working on day one.
- Positive: during the first project the platform is shaped by real needs instead of guesses.
- Negative: keeping the boundary needs discipline (CI check, reviews).
- Negative: the wrap-up step (release, docs, template) delays project features a little, on purpose.
- Crate and package names use the `skali` prefix (e.g. `skali-core`, `skali-auth`, `@skali/client`).
