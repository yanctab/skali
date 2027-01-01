# skali

skali helps small organizations use LLMs: a panel of tiles, an admin
interface, and the organization's context served to any LLM over MCP.
This repo is the generic platform. What is specific to one customer
lives in that customer's own variant repo, which has skali as a
submodule.

Read `docs/vision.md` first, then the decision records in `docs/adr/`.
They are the reason behind everything here; a change that goes against
one needs a new decision record, not a quiet exception.

## Layout

- `backend/crates/module-api` — the contract between skali and a tile.
  The one crate every tile depends on.
- `backend/crates/module-api-macros` — compile-time helpers that
  module-api re-exports (`embed_migrations!`); a tile never depends on
  it directly.
- `backend/crates/server` — the skali program as a library: takes the
  tiles of a build and runs them.
- `backend/crates/testing` — test support for tiles (`skali-testing`):
  calls a tile's routes through the real router on a fresh database.
- `backend/crates/crawling` — `skali-crawling`, shared code a tile may choose to use: the fetch
  of a page and the `robots.txt` reader (ADR 0028).
- `tiles/<id>/` — one folder per generic tile: `README.md` (the tile
  spec), `backend/`, later `frontend/`, and `api/` when other modules
  need something of it: the offer crate, only names and types (ADR 0036).
- `frontend/client` — `@skali/client`, plain TypeScript: the only way
  the frontend talks to the server.
- `frontend/ui` — the panel app, skali's one frontend. Name, logo,
  colours and fonts are in `src/theme.ts`. The shared UI kit is
  `frontend/kit` (`@skali/kit`).
- `deploy/` — the images (`images/`), the Helm chart `skali` (`chart/`)
  and what the local cluster needs besides it (`cluster/`).
- `examples/<variant>/values.yaml` — the values of skali's own example
  deployments; a variant repo has them in `deploy/<variant>/`.
- `variants/<name>.json` — the tiles built into a variant, as `{ "tiles": [...] }`. This repo has
  `demo`, with every tile, and the examples `club` (a typical sports club)
  and `company` (a typical company). See ADR 0025.
- `panel-<variant>.json` — a variant's panel config: the panel's name,
  header, sections and order of tiles. `panel-skali.json` is used when no
  variant is given.
- `skali.just` — the recipes every skali repo has; a variant repo
  imports it.
- `rust-toolchain.toml` — the one Rust version that builds skali.
- `scripts/` — the scripts the recipes call.
- `.github/settings.json` — the GitHub settings skali's repo and the plugin repos are to have.
  `just github-settings [repo]` compares them with what is live; with `--apply` it sets them, which
  only the maintainer does. The recipe is skali's own, in `justfile`.
- `ywflow.yaml` — the workflows of the ywflow tool for this repo (session,
  tile, execute), and the sessions that work together (`ywflow orchestrator`,
  `ywflow worker worker-1`, `ywflow tester tester-1`, `ywflow designer`,
  `ywflow questions`), run with the skali plugin.
- `docs/` — vision and decision records.

## Rules

- Use just recipes for everything. `just --list` shows them, and
  `just --dump --dump-format json` gives the list to tools. Never call
  cargo, npm, pnpm, sqlx, helm or docker compose directly.
- While working, run `just test <target>` (a tile or a crate, for
  example `just test hello`); run `just test` before a pull request. CI
  runs lint and test (`just ci-gate`), not selftest. Whenever you change
  a recipe or a script, you must run `just selftest`, which tests the
  recipes the way a variant repo uses them, locally before the pull
  request.
- Recipes are thin: logic goes in a script or in the skali program.
  Recipe arguments are positional (`just build demo`); further options
  are flags handed to the script.
- Nothing in this repo may name a customer: no names, domains,
  addresses or texts, in code or in docs. Examples use a neutral club.
  `just lint` searches for the words of your own list, `~/.config/skali/boundary-words` (a
  checkout's `.boundary-words` is a second source).
- A tile depends only on `skali-module-api` and, if it wants them, on
  skali's shared crates (today `skali-crawling`; a new one takes a
  decision record, ADR 0028) and on the offer crates of other modules
  (`tiles/<id>/api`, ADR 0036), never on the server crate or on another
  tile's crate or tables. For its tests only, it may list `skali-testing` under
  `[dev-dependencies]`.
- A new tile goes into the `demo` variant, which must have every tile, and
  into the examples it suits, `club` or `company`; add it to the panel
  config of each, and to `panel-skali.json`.
- Every tile names the permission that makes it available. Access is
  denied by default.
- Facts about a build come from `just describe <variant> --json`, not
  from prose. The tile ids for a panel config also come from `just tiles
  <variant>`, which works without a valid one; `just panel-init <variant>`
  writes the first one.
- Write the test first: one failing test per acceptance criterion, then
  the code that makes it pass.
- Any change to `frontend/` or `tiles/*/frontend` loads the
  frontend-design skill first, then reads `frontend/kit/DESIGN.md`, and
  keeps to the kit catalogue (`frontend/kit/README.md`). See ADR 0019.
- No text a person reads or hears is written into a page: it goes into the
  module's text files, as the kit catalogue says, and `just lint` refuses it.
  Every page of skali is moved, so this repo has no `eslint-suppressions.json`,
  and it never comes back: never make one, by hand or with `just lint
  --list-old-pages`, to get new text past lint. See ADR 0032.
- Whenever a task needs a new external tool, add it to
  `scripts/setup.sh`.
- The Rust version is pinned in `rust-toolchain.toml`, for development
  and CI alike. Bump it by changing that file in a pull request of its
  own, with the fixes for any new lint.
- Never commit to main. Feature branch, pull request, squash merge.
- Commit messages follow Conventional Commits:
  `<type>(<scope>): <summary>`, types `feat`, `fix`, `docs`, `chore`,
  `refactor`, `test`, `ci`.
