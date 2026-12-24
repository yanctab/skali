# ADR 0015: The panel editor

- Status: Accepted
- Revised by: ADR 0017 (§1 and §2: the edit view edits on/off and access in an edit box on the
  tile; section, order and the panel's texts are set at build time), ADR 0021 (§1: edit view is
  started and stopped from the menu and the editing bar, not by a switch on the panel)
- Date: 2026-12-22
- Changes: ADR 0010 §6 and ADR 0005 §7 (where an admin edits a tile's settings)

## Context

- ADR 0010 §6 puts "which tiles are turned on" in the admin interface, and ADR 0005 §7 lists
  tiles (turned on, who gets them, visibility, order) among its pages.
- These settings shape the panel. An admin who changes them on another page has to go back to
  the panel to see the result, and cannot group related tiles at all.

## Decision

### 1. On/off and access are edited on the panel

(Revised by ADR 0017.)

- Whether a tile is **on or off**, and **who may use it**, is edited in place, on the panel's
  **edit view**, in an **edit box on the tile**. Who may use a tile can also be changed on the
  admin interface's pages for groups and users.
- A tile's **section, order and visibility**, the panel's **name** and the texts of its **welcome
  section** (label, heading, short description, and whether it is shown) are **set at build time**,
  in the variant's panel config (ADR 0017). They are not edited in the browser or with
  `skali admin`.
- The edit view is for admins. It is a switch on the panel, held by the page only: it is not
  saved and not part of the address, and it is off each time the page is loaded.
- With the edit view on, every tile of the panel config is shown, the switched-off ones greyed out
  in place, and a click opens the tile's edit box instead of the tile. With it off, the admin sees
  the panel without switched-off tiles and without empty sections. That is still **an admin's
  view**, not what each member sees, and the panel says so.
- Each change is saved by itself and audited, and `skali admin` can make the same changes.

### 2. The panel has sections

(Revised by ADR 0017.)

- A **section** is a heading on the panel with the tiles under it. The sections, their titles,
  their order and the order of their tiles are **set at build time**, in the panel config.
- A tile is in at most one section. Tiles in none come first, without a heading, so a panel
  without sections is a plain grid of tiles.
- A section only arranges the panel. It gives no access: who may use a tile is still decided per
  tile (ADR 0011).

### 3. Section titles and the panel's texts are user content

- A section title is written by the organization, in the panel config (ADR 0017), so it is
  **stored as written and never translated** (ADR 0005 §12). The platform's own texts around it
  are translated as usual.
- The same goes for the panel's name and welcome texts, except that line breaks in them become
  spaces.

## Consequences

- Positive: the admin sees the result of a change where it is made.
- Positive: the admin interface has one page less to build.
- Negative: the panel page has two modes, and admin controls live in the page every member uses.
- Negative: two admins who edit at the same time overwrite each other; the last change wins.
- Negative: a deployment with another UI language still shows section titles and the
  panel's texts as typed.
