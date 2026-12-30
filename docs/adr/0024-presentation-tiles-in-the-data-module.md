# ADR 0024: A tile that only presents a module's data may be a tile of that module

- Status: Accepted
- Date: 2026-12-24
- Revised: 2026-12-27 (§2: when the settings get an admin tile of their own; PRD #752)
- Revised: 2026-12-29 (§4: the colours of a presentation and of its data module)
- Changes: ADR 0012 (§4: where a tile's admin-only configuration is; §7: when a module is split).
  See "Edits made in other documents" at the end.

## Context

- ADR 0012 §7 starts with one module per feature and splits a module when a second, separate
  feature needs its data. Its example of such a feature is a later referee tool.
- ADR 0012 §4 says that configuration which only admins may touch is its own tile, left without
  grants.
- The first new use of the games is the weekend post: a picture and a text of the coming weekend's
  home games, made to be shared. It has no data of its own beyond its settings. It only shows the
  games in another form, and by the letter of §7 it could still be read as a feature of its own.
- A module of its own would need what ADR 0012 §7 leaves open: how one module declares that it
  needs another, and the functions the owner of the data offers it. A tile that only presents the
  games is too little to decide that on.
- An admin looks for a setting under the name of what it sets. A few settings are found well
  enough beside the data's own. Many of them, or the sending of mail, are not: nobody looks for
  mail and look under the module's own settings.

## Decision

### 1. A presentation tile is a tile of the module that owns the data

A tile that only presents a module's data in another form, and has no data of its own beyond its
settings, may be a tile of that module. The weekend post is a tile of `calendar`, which holds the
games (it began in a module for the games alone, PRD #604), with its own panel entry, its own
permission and so its own grant (ADR 0012 §5).

### 2. Its configuration is a tab of the module's admin tile, or an admin tile of its own

The admin-only configuration of such a tile may be one tab in the module's existing admin tile,
and then takes the permission of that admin tile. Once it is **more than one tab, or includes
sending**, it gets **an admin tile of its own**, with a permission of its own, in the same module.
The reason is that nobody looks for mail and look under the module's own settings.

### 3. What stays as it was

A second feature with data of its own is still its own module. A real dependency between two
modules still waits for the decision record that ADR 0012 §7 asks for.

### 4. A presentation may keep colours of its own

Each team of the calendar has a colour, one of the kit's sixteen, which the calendar stores and
shows on its pages: it is data of the module (`tiles/calendar/README.md`, "Team colours"). A
presentation tile does not have to use it. The weekend post keeps its own colours, two for its
chips, chosen in its look: it is a picture made to be shared, in the club's look, on a background
of the club's choosing, where sixteen colours chosen to be read on a page are not made to be.

## Example

Example Club's office is granted the weekend post and not the game schedule. It opens the tile and
reads next weekend's days there. An admin sets how the post looks under Weekend post settings, a
tile of its own, since the post's settings are several tabs and include its mail. Calendar
settings keeps the sources.

## Consequences

- Positive: a new way to show data needs no contract between modules.
- Positive: an admin finds the settings of a presentation under its own name, and they can be
  given to someone without the module's other settings.
- Positive: the tile's grant is still its own, so who may make the post is decided apart from who
  may read the schedule.
- Negative: a module may then have two admin tiles, and an admin has to know which holds what.
- Negative: a variant cannot build the calendar without the weekend post; it can only leave the tile
  off or without grants.
- Negative: should the weekend post get data of its own, moving it out of `calendar` means moving
  its settings.

## Edits made in other documents (2026-12-24)

- ADR 0012: header line.
- The games module's README: the tile, the permission, the route and the page. They are in
  `tiles/calendar/README.md` since PRD #604.

## Edits made in other documents (2026-12-27)

- ADR 0012: the header line of this record says when the configuration is a tile of its own.

The calendar README and the other documents that name the tiles change with the slices of PRD #752
that build them.
