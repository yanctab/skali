# ADR 0012: The module contract stays small

- Status: Accepted
- Date: 2026-12-21
- Revised: 2026-12-22 (§7: when to use one module and when several)
- Changes: ADR 0005 (what the contract holds, the route prefix, which tile an action belongs
  to), ADR 0010 (what the admin interface covers)
- Revised by: ADR 0018 (§2: the contract also holds commands, one tick function and an audit call;
  §3: command-line commands are no longer the module's own, and how background work is started is
  decided)
- Revised by: ADR 0020 (§2: the contract also holds MCP tools)
- Revised by: ADR 0022 (§2: the contract also holds a lookup of display names)
- Revised by: ADR 0024 (§4 and §7: a tile that only presents the data may stay in the data's
  module; its configuration may be a tab of the admin tile, or is an admin tile of its own once it
  is more than one tab or includes sending)
- Revised by: ADR 0028 (§3: the first shared code a module chooses to use is `skali-crawling`; it
  is not part of the contract)
- Revised by: ADR 0030 (§2: the context also gives skali's timezone)
- Revised by: ADR 0031 (§2: the context also sends mail; §3: mail is no longer the module's own)
- Revised by: ADR 0032 (§2: the context also gives the language in force)
- Revised by: ADR 0036 (§2: the contract also holds what a module needs and offers, and the context
  calls it; §7: how one module needs another)
- Revised by: ADR 0033 (§2: the context also says whether mail is set up)
- Revised by: ADR 0034 (§2: the contract also holds a tile's note on its card; the context also
  gives a page's address)
- Revised by: ADR 0036 (§2 and §7: a module needs and calls what another one offers)
- Revised by: ADR 0037 (§2: the context also lists and registers users, mails a user by id, and
  a module may declare what to do when an account is deleted)

## Context

- ADR 0005 puts a full framework into the module contract from the start: settings with a
  generated form, jobs with schedules the admin can override, a generated command line per
  module, mail, file storage and an outgoing HTTP client. None of it is built, and no tile
  needs it yet.
- A tile is first of all two things: a unit on the panel that the admin turns on and gives to
  groups, and a way to divide the code so that a custom skali can be built for each
  organization. What a tile does inside, such as running a crawler on a schedule, is that
  tile's own work.
- "Tile" and "module" are used for the same thing in places, which hides a case that matters:
  one piece of code with one set of data and two tiles, where one tile is for admins and the
  other for a group. Example: a tile where an admin schedules a crawler that fetches a season's
  games, and a tile where coaches see the games.
- With several tiles in one module, the access check of ADR 0011 was built to ask whether *any*
  tile of the module is granted. A coach who has the games tile would then pass the grant check
  for the crawler's actions too.

## Decision

### 1. Words

- A **tile** is what shows on the panel and what the admin configures: on or off, order,
  visibility, who gets it.
- A **module** is the code: one folder under `tiles/`, one crate, one database schema. It has
  zero, one or several tiles and owns its data and its routes.
- The folder stays `tiles/<id>/` (ADR 0010 §3); the id is the module's id.

### 2. What the contract holds

The contract between skali and a module is:

- the descriptor: identity, tiles, permissions, scope types, migrations;
- routes, mounted by skali, each naming the permission that guards it;
- command-line commands, mounted as `skali <module-id> ...`, each naming the permission that
  guards it, and at most one tick function (ADR 0018);
- a context for the module's handlers, commands and tick with four things: who is acting, the
  permission check, the module's own database, and the audit call (ADR 0018).
  (Revised by ADR 0030: the context also gives skali's timezone, `ctx.timezone()`, in routes,
  commands, tools and the tick.)
  (Revised by ADR 0031: the context also sends mail, `ctx.mail().send(..)`, with no permission of
  its own.)
  (Revised by ADR 0033: the context also says whether mail is set up, `ctx.mail()`'s state, with
  nothing secret in it.)
  (Revised by ADR 0034: a module may give a tile a note, read by the server when it builds the
  panel, `Module::tile_note(..)`; the context also gives a page's public address,
  `ctx.page_url(..)`.)
  (Revised by ADR 0032: the context also gives the language in force, `ctx.language()`, in routes,
  commands, tools and the tick; there is no translation function.)

Nothing else is part of the contract now.

### 3. What a module brings itself, until it is reused

- Settings, schedules and background work, file storage and an outgoing HTTP client are
  **not** in the contract. A module that needs one of them builds it as part of its own code, and
  may use third-party crates for it (ADR 0018).
  (Revised by ADR 0031: mail is in the contract. skali has one mail sender; its second user is
  the platform's own mails.)
- When a second module needs the same thing, it moves into skali as shared code that a module
  chooses to use, through its own decision record. This is the rule ADR 0005 §10 already has
  for domain helpers, now applied to these parts too.
- A module's background work is started by `skali tick`, which calls the module's tick function
  (ADR 0018). What is due then is the module's own. Running it in a deployment belongs to the
  deployment work.
- Not changed by this record: translations (ADR 0005 §12), the MCP interface (ADR 0005 §11,
  ADR 0006) and the generated API client (ADR 0001, ADR 0005 §7). They are built when their
  turn comes.

### 4. The admin interface does not reach into a tile

- The admin interface covers skali itself: users, groups, scoped roles, the tiles (on or off,
  order, visibility, who gets them) and the audit log. It does not show or change a tile's
  schedules, job runs or settings.
- A module's configuration is on a tile page (ADR 0010 §6). Configuration that only admins may
  touch is its own tile, left without grants: only admins see and use it.

### 5. An action belongs to a tile

- Every permission a module declares belongs to one of the module's tiles. A module with one
  tile needs to say nothing; a module with several names the tile per permission.
- The grant check of ADR 0011 asks about **that** tile: the action is allowed only when the
  tile it belongs to is turned on and granted to the caller, and the action's own rule holds.
- An admin may do everything, as before, so an admin-only tile's page can still read what
  another tile of the module shows.
- In the example: "configure the crawler" and "run the crawler" belong to the crawler tile,
  which has no grants; "read games" belongs to the games tile, granted to the coaches. A coach
  is refused the first two whatever else they hold.

### 6. Module routes are under `/api/modules/<id>`

- A module's routes are mounted at `/api/modules/<id>`, not `/api/svc/<id>`.
- The tile side stays where it is, served by the platform for every module: `/api/panel` and
  `/api/admin/tiles`.

### 7. One module per feature, split on the second user

*Added 2026-12-22.*

- Start with **one module per feature**. When the feature needs configuration that only admins
  may touch, that is a second tile in the same module (§4, §5), not a second module. The
  `hello` module shows the pattern.
- **Split a module** when a second, separate feature needs its data. Example: importing games
  and showing the schedule are two tiles of one module; a later referee tool that needs the
  games is its own module.
- A module still never reads another module's tables. When the first split happens, the second
  module calls functions that the owner of the data offers. How a module declares that it needs
  another one is decided then, in its own decision record.
  (ADR 0036: the one way a module gets another module's data is to call what that module offers.)
- Permissions are checked by the server on every request, never only by hiding things in the
  UI. A route that shows another module's data needs a permission strict enough for that data.

## Consequences

- Positive: the contract is small enough to build and to learn in one go, and a tile can be
  written as soon as routes exist.
- Positive: shared code is shaped by two real users instead of by a guess.
- Positive: an admin-only tile and a group tile can share one module without the group
  reaching the admin's actions.
- Negative: the first module that needs a schedule or mail builds it alone, and moving it into
  skali later is extra work.
  (Revised by ADR 0031: mail is in skali before any module has built it.)
- Negative: until something is shared, two modules may solve the same need in different ways.
- Negative: the admin has no single place that lists what runs in the background.
- Negative: splitting a module later means moving its tables; accepted, because guessing the
  boundaries early costs more.

## Edits made in other documents (2026-12-21)

- ADR 0005: header line; the route prefix in §2 and §7; "job runs" removed from the admin
  interface in §7 and §10; jobs, mail and file storage in §10 marked as shared code that comes
  with reuse. Sections 4, 8 and 9 are left as written and are to be read as what
  shared code may look like later, not as the contract. (ADR 0018 has since taken commands and
  the audit call into the contract, in the form it describes.)
- ADR 0010: header line; "job runs" removed from the admin interface in §6.
- `docs/vision.md`: the line about the consistent surface.

## Edits made in other documents (2026-12-26)

- By ADR 0031, in this record: header line; note in §2 that the context sends mail; mail taken
  out of the list in §3; note in the consequences.

## Edits made in other documents (2026-12-27)

- By ADR 0034, in this record: header line; note in §2 that the contract also holds a tile's note
  and the context gives a page's address.
