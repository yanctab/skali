# ADR 0017: The panel layout moves into the build, the look into the admin interface

- Status: Accepted
- Date: 2026-12-23
- Changes: ADR 0015 (what the edit view edits), ADR 0010 §4/§5/§6 (a variant's panel config; who
  sets the look; what is set at build time), ADR 0002 (the layout is not database configuration;
  grants to single users), ADR 0003 and ADR 0005 (branding no longer waits for a `brand` tile),
  ADR 0011 (grants to single users), ADR 0016 (what deleting an account erases). See "Edits made in
  other documents" at the end.
- Revised by: ADR 0019 (§4: the theme has five colour roles)
- Revised by: ADR 0030 (§4: the timezone is a platform setting beside the look)
- Revised by: ADR 0032 (§1: the panel config may give a starting language; §4: an admin's choice of
  language goes on top and is no part of the theme)

## Context

- ADR 0015 lets an admin shape the panel on the panel itself: on or off, section, order,
  visibility, the panel's name and its welcome section. In use this is clumsy. Arranging a grid
  one click and one save at a time is slow, and the edit view mixes layout with everything else.
- The layout is then runtime data. It is hard to review, to repeat in another deployment or to
  bring back.
- The thing an admin most often wants to do on a tile, deciding who may use it, cannot be done
  there. A tile cannot be given to one person at all.
- The look, which an organization does want to change itself, is compiled into skali. ADR 0010 §5
  leaves logo, colours and fonts to a later `brand` tile, so until then every panel looks like
  skali's.

## Decision

### 1. The panel's layout is part of the build

- Each variant has a **panel config**: a JSON file `panel-<variant>.json`, or `panel-skali.json`
  when no variant is given. Where there is no `panel-skali.json`, the file of the variant that is
  then built is used.
- The panel config holds:
  - the panel's **name**;
  - the **header** (the welcome section of ADR 0015): label, heading, description, and whether it
    is shown;
  - the **sections**, each with a title and its tiles;
  - the **order** of the sections and of the tiles. Tiles outside any section come first.
- A tile entry may say whether the tile is shown as locked or left out (hidden) for someone who
  may not use it. Without that, the tile's declared visibility is used.
- (Added by ADR 0032: the panel config may give the **starting language**.)
- **The panel config has no users, groups or grants.** It has no field for them, and an unknown
  field is an error. Who may use a tile is never decided by a file in a repo.
- The build looks for the file in the directory `just` was run from, then in the directory of the
  justfile. It stops if there is none, and if the file does not fit the build: malformed, an
  unknown field, a tile that is not in the build, a tile listed twice or a section without a
  title. There is no silent default layout.
- The file is baked into the build. The running program does not read it, and a change of layout
  or header is a new build and deployment.
- A tile listed in the config starts switched on. A tile that is in the build but not in the
  config is never shown, to admins either.
- Section titles and header texts are still written by the organization: stored as written and
  never translated (ADR 0015 §3).

### 2. The edit view keeps on/off and access

- The panel keeps the admin's edit view. A click on a tile there opens an **edit box on that
  tile**.
- The edit box holds two things: **on or off**, and **who may use the tile**: groups, single
  users, all logged-in users, and the public where the tile allows it (ADR 0011).
- A switched-off tile is left out for everyone else. The edit view shows it, marked as switched
  off.
- Section, order, visibility, name and header are no longer edited in the browser or with
  `skali admin`.
- The same grants can be changed on the admin interface's pages for groups and users. There is one
  source of truth, every change is audited, and `skali admin` can make the same changes.

### 3. A tile can be granted to a single user

- Beside a group, all logged-in users and the public, a grant can name **one user**. Groups stay
  the main way to give access; this is for the case where one person needs a tile.
- The grant belongs to the user row and **goes away when the user row is deleted**. Deleting an
  account keeps the row (ADR 0016), so it removes the account's grants itself, in the same
  transaction.
- Everything else in ADR 0011 stands: an admin may do everything, and no grant means admins only.

### 4. The look is a platform setting

- The **theme** is a setting of the platform, set by an admin on a Theme page and applied at
  runtime:
  - five colour roles: the dark surface (hero), the primary colour, the accent, a secondary
    colour and the light page background (ADR 0019, which also says what is derived from them);
  - the logo;
  - the background: plain, or an image.
- It applies to every page, before login too, so visitors are served it without a permission. Only
  an admin changes it, and every change is audited.
- **Text on hero, primary, accent and secondary must reach a contrast of 4.5:1** (WCAG AA), and
  so must skali's text colour on the page colour (ADR 0019 §2). A change that does not is refused
  with the reason.
- **The logo** is at most 1 MB and is also the **favicon**.
- **The background image** is at most 2 MB.
- Both images are **PNG, WebP or JPEG only**, checked by their content. **No SVG**, because it can
  carry script.
- Images are stored by the platform and served by skali itself.
- Fonts stay as skali ships them (ADR 0013). The theme file of the frontend keeps skali's defaults,
  and the stored theme goes on top of them.
- (Revised by ADR 0030: the **timezone** is a platform setting too, stored next to the theme. An
  admin sets it on the General page, not on the Theme page.)
- (Added by ADR 0032: the **language** an admin chooses is a platform setting too. It goes on top of
  the panel config's, is stored apart from the theme and is left alone by a reset of the theme.)

### 5. The `brand` tile is deferred

- The look is a platform setting and **not a tile**.
- The `brand` tile is **deferred, not dropped**. If it comes back, it reads the stored theme and
  serves it over MCP together with the tone of voice. It does not own the colours or the logo.
- Until then, brand material reaches an LLM only as context documents of kind `brand`
  (ADR 0006 §4).

## Example

A club's variant has a `panel-club.json` next to its justfile. It names the panel, shows a welcome
header and puts the match calendar under the section "Coaches". The file does not say who the
coaches are. After deployment an admin uploads the club's logo and picks its colours, opens the
edit view, and gives the match calendar to the group "coaches" and to the one person in the office
who is not a coach.

## Consequences

- Positive: the layout is reviewed, versioned and deployed like the rest of the build, and can be
  carried to another deployment.
- Positive: access is given where the tile is, and the edit view has one job.
- Positive: an organization gets its own logo, colours and background without a build.
- Negative: changing the layout, the name or the header needs a new build and deployment, so an
  admin who does not maintain the variant cannot do it.
- Negative: the layouts stored by existing deployments are dropped. skali is not launched yet.
- Negative: the platform stores and serves uploaded images, and has to check them.
- Negative: there are two places that shape the panel, the config and the database.

## Edits made in other documents (2026-12-23)

- `vision.md`: the panel's layout is part of the build; the admin sets logo and colours; the design
  language over MCP is deferred.
- ADR 0002: the layout is not database configuration; a tile can be given to a single user.
- ADR 0003: the admin sets logo and colours; the panel's name is in the panel config; tiles are
  turned on and off in the edit view; `brand` is deferred.
- ADR 0005: §7 the admin interface and the edit view; the admin interface sets the look; §10
  `brand` is deferred.
- ADR 0010: §4 a variant also has a panel config; §5 the admin sets logo and colours, and the
  `brand` tile is deferred; §6 section and order are set at build time; Consequences.
- ADR 0011: "Grants are the gate" includes grants to the user directly.
- ADR 0015: §1 the edit view edits on/off and access in an edit box on the tile; §1 and §2 section,
  order and the panel texts are set at build time.
- ADR 0016: tile grants to the user are erased.
