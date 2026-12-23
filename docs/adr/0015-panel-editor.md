# ADR 0015: The panel editor

- Status: Accepted
- Date: 2026-12-22
- Changes: ADR 0010 §6 and ADR 0005 §7 (where an admin edits a tile's settings)

## Context

- ADR 0010 §6 puts "which tiles are turned on" in the admin interface, and ADR 0005 §7 lists
  tiles (turned on, who gets them, visibility, order) among its pages.
- These settings shape the panel. An admin who changes them on another page has to go back to
  the panel to see the result, and cannot group related tiles at all.

## Decision

### 1. Tile settings are edited on the panel

- A tile's settings **on or off, section, order and visibility** are edited in place, on the
  panel's **edit view**. The admin interface gets no page for them. This amends ADR 0010 §6 and
  ADR 0005 §7 for these four settings only.
- The rest of the admin interface stays as planned there: users, groups and scoped roles, who
  gets a tile, language, audit log, recent problems. The edit view may show who has been given a
  tile, but does not change it.
- The edit view is for admins. It is a switch on the panel, held by the page only: it is not
  saved and not part of the address, and it is off each time the page is loaded.
- With the edit view on, every tile of the build is shown, the switched-off ones greyed out in
  place, and a click selects a tile instead of opening it. With it off, the admin sees the panel
  without switched-off tiles and without empty sections. That is still **an admin's view**, not
  what each member sees, and the panel says so.
- The edit view also edits the panel's **name** and the texts of its **welcome section** (label,
  heading, short description), and turns that section off and on. Off keeps the texts.
- Each change of a tile or a section is saved by itself. The name, the welcome texts and the
  section's switch are saved together, with one button. Every change is audited, and
  `skali admin` can make the same changes.

### 2. The panel has sections

- A **section** is a heading on the panel with the tiles under it. An admin adds, renames, moves
  and removes sections.
- A tile is in at most one section. Tiles in none come first, without a heading, so a panel
  without sections is a plain grid of tiles.
- A section only arranges the panel. It gives no access: who may use a tile is still decided per
  tile (ADR 0011). Removing a section removes no tile and no grant.

### 3. Section titles and the panel's texts are user content

- A section title is written by the admin, so it is **stored as written and never translated**
  (ADR 0005 §12). The platform's own texts around it are translated as usual.
- The same goes for the panel's name and welcome texts, except that line breaks in them become
  spaces.

## Consequences

- Positive: the admin sees the result of a change where it is made.
- Positive: the admin interface has one page less to build.
- Negative: the panel page has two modes, and admin controls live in the page every member uses.
- Negative: two admins who edit at the same time overwrite each other; the last change wins.
- Negative: a deployment with another UI language still shows section titles and the
  panel's texts as typed.
