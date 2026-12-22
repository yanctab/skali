# ADR 0013: Frontend toolchain

- Status: Accepted
- Date: 2026-12-22
- Changes: ADR 0001 (the client's types are hand-written for now)
- Revised: 2026-12-22 (§1: fonts)

## Context

- ADR 0001 and ADR 0010 decide one frontend in TypeScript with React and Vite, a client package
  that everything goes through, and tile pages built in per variant. They do not say how the
  packages are managed, built, tested or served in development.
- A variant repo builds the frontend from skali's packages under `skali/` and, later, from its
  own tiles. Both must resolve to the same client and UI kit.

## Decision

### 1. Tools

| What | Choice |
|---|---|
| Runtime | Node 22 (22.12 or later) |
| Package manager | pnpm 10, with a workspace |
| Build and dev server | Vite, with React and TypeScript in strict mode (ADR 0001) |
| Router | React Router |
| CSS | Tailwind, as in the prototype ADR 0001 mentions |
| Icons | Lucide |
| Fonts | npm packages built into the frontend |
| Unit tests | Vitest |
| Lint and format | ESLint with the TypeScript rules and an import-boundary rule; Prettier |
| Browser smoke test | Playwright |

`just setup` installs Node and pnpm; the major versions are in `scripts/lib.sh`, and CI uses
the same ones. Icons, the import-boundary rule and the smoke test are chosen here and added when
the first work that needs them is done.

Fonts are served by skali with the rest of the frontend, never fetched from a third party
(revised 2026-12-22): opening a page tells no other host about its reader.

### 2. Folders and packages

- `frontend/client` is `@skali/client`: plain TypeScript, takes its fetch function as a
  dependency (ADR 0001).
- `frontend/ui` is the panel app, the one frontend (ADR 0001).
- `frontend/kit` is `@skali/kit`, the shared UI kit: `frontend/ui` is taken.
- A tile's pages are in `tiles/<id>/frontend` (ADR 0010).
- `frontend/lint` holds ESLint, Prettier and their configuration, shared by all frontend
  packages, and the TypeScript settings they extend (`base.tsconfig.json`).
- `just lint` and `just fmt` cover the frontend folders of the repo being built: `frontend/*`
  and `tiles/*/frontend`. A folder with TypeScript files needs a `tsconfig.json`.

### 3. The workspace is the repo being built

- The pnpm workspace root is the variant repo, or the skali repo itself.
- `scripts/workspace.sh` writes `pnpm-workspace.yaml` there with the package paths, including
  the ones under the `skali/` submodule. So every package resolves to one client and one UI kit.
  The file is generated and not committed; a variant repo ignores it, as skali does.
- The lock file `pnpm-lock.yaml` is at the workspace root and committed.
- The recipes are the only way in: `just build`, `just dev` and `just test` install what is
  needed first.
- `just build <variant>` checks the types and writes the static files to
  `target/variant/<variant>/frontend`, which is not committed.

### 4. Client types are written by hand, for now

ADR 0001 calls for types generated from the OpenAPI spec. There is no spec yet and the frontend
needs few types, so they are written by hand in the client, kept small, and match the server's
JSON. Generating them is a later piece of work; this section then ends.

### 5. Development

- `just dev` runs the program and the Vite dev server side by side. The dev server serves the
  pages with hot reload on `http://localhost:5173` and passes `/api` on to the program.
- `SKALI_PUBLIC_URL` is the dev server's address in development. The browser's Origin header
  then matches it, so the server's cross-site check stays on (ADR 0002).
- The program does not serve static files; production routing stays as in ADR 0001.

## Consequences

- Positive: one workspace per built repo, so there is one copy of the client and of React.
- Positive: development behaves like production for login and writes.
- Negative: a hand-written type can drift from the server until types are generated.
- Negative: `just build`, `just dev` and `just test` need Node, pnpm and, the first time,
  access to the package registry.
- Negative: in development the page must be opened on `localhost:5173`; from another address,
  such as `127.0.0.1`, writes are refused.
