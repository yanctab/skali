# ADR 0014: The tile frontend contract

- Status: Accepted
- Date: 2026-12-22
- Revised: 2026-12-22 (§2: a page may call another module's API)
- Revised by: ADR 0019 (§3: the kit catalogue is the design vocabulary; lint refuses hard-coded
  colours)
- Revised by: ADR 0032 (§3: a tile's text files, and lint refuses text written into a page)
- Changes: ADR 0010 (how a tile's pages reach the build)

## Context

- ADR 0010 puts a tile's pages in `tiles/<id>/frontend` and builds them into skali's one
  frontend, per variant. It does not say what that folder has to offer, or what it may use.
- A tile's backend already declares where its pages are: each tile on the panel has a route
  (ADR 0012: a module has zero, one or several tiles).

## Decision

### 1. What a tile frontend exports

- The folder is a package of the workspace with a `package.json` and a `tsconfig.json`. Its
  entry is `src/index.ts`.
- The entry exports `pages`, a map from page routes to page components (`TilePages` of
  `@skali/kit`):

  ```ts
  export const pages: TilePages = { "/hello": GreetingPage };
  ```

- A key is a route the module's backend declares on one of its tiles, written as the backend
  writes it. It may have parameters in React Router's form (`/news/:id`).

### 2. What a page receives

`TilePageProps` of `@skali/kit`:

| Prop | What it is |
|---|---|
| `moduleId` | the page's own module; its routes are under `/api/modules/<module id>` |
| `tileId` | the tile whose route the page is; `hello-admin`, for example, is a tile of the module `hello` |
| `params` | the route's parameters |
| `client` | the client of `@skali/client`, made by the shell |

A page talks to the server only through `client`, and does not make its own. The shell's
client handles what is the same for every page:

- a 401 sends the visitor to login, and back afterwards;
- a 403 on a read replaces the page with the not permitted page;
- a 403 on a write, and every other refusal, is the page's to show.

**A page may call another module's API**, by giving the client that module's id. The server checks
what the user may do, not which page asks:

- The user needs the permission of the route that is called, so the tile it belongs to must be
  granted to them too (ADR 0012 §5). A refused read replaces the whole page, as above.
- The other module may be missing from the build. Its routes then answer 404, and the page must
  handle that.
- This is for data the user may see anyway. When the server itself needs another module's data,
  ADR 0012 §7 applies.

### 3. What a tile frontend may import

- `@skali/client` and `@skali/kit`, and `react`, which the pages are written in. Nothing of
  the panel app, no router, no other tile.
- Pages get their look from the kit. The app's Tailwind build is not promised to read tile
  folders, so a look the kit lacks is added to the kit.
- The **kit catalogue**, `frontend/kit/README.md`, is the design vocabulary of a page: it lists the
  kit's components and variants and when to use each. Their colours and motion follow the theme
  and skali's form language (ADR 0019).
- A page writes no colour of its own. `just lint` refuses a hard-coded colour (ADR 0019 §5).
- (Added by ADR 0032: a tile keeps its texts in one file per language in its `frontend/` folder,
  joined with the helper of `@skali/kit`, and a page asks for a text by name. A tile may have one
  language only. `just lint` refuses text written into a page, and dates, numbers and comparisons
  written without the kit's helpers.)

### 4. Pages and routes match

- Every key of `pages` is a declared page route, and every declared page route has a page.
- A tile without a `frontend/` folder is skipped. A backend-only tile that declares a page
  route opens the not found page; this is accepted.
- No two tiles declare the same page route, and none declares `/login`, `/setup`,
  `/account`, `/admin` or a route under `/admin/`, which are the shell's. (`/admin` was
  added when the admin pages came, PRD #122.)

`just lint` checks section 3; in a test file a tile frontend may also import `vitest`.
`just test` checks this section for every variant, against `describe --json` (revised by
ADR 0029: for the test variant, which has every tile). `just build` does
not check, so the shell mounts the pages whose route is declared and leaves the others out.

### 5. How pages get into a build

- `scripts/variant-pages.sh` writes the page registry of a variant to
  `.skali/pages/<variant>.ts`: for each of the variant's tiles with a `frontend/` folder, its
  `pages` and the routes `describe --json` gives for it. The app imports it as
  `virtual:skali-pages`.
- It finds and refuses tiles as the program's generator does, so both builds agree on what a
  variant is.
- The workspace holds the tile frontends of the repo and of skali, not only those of one
  variant, so the lock file is the same whichever variant is built. The registry alone decides
  what is in a build.

## Consequences

- Positive: a page is one entry in a map, and the backend stays the only list of routes.
- Positive: a change in the panel app does not break a tile.
- Positive: 401 and 403 look the same on every page without work in the tiles.
- Negative: a page that reads something only some users may see is replaced as a whole when
  that read is refused.
- Negative: the dependencies of a generic tile's pages are installed also for a variant that
  leaves the tile out.
