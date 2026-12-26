# ADR 0024: A tile that only presents a module's data may be a tile of that module

- Status: Accepted
- Date: 2026-12-24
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
- A second admin tile for its settings would put two "settings" cards beside each other for what
  an admin sees as one thing, the games.

## Decision

### 1. A presentation tile is a tile of the module that owns the data

A tile that only presents a module's data in another form, and has no data of its own beyond its
settings, may be a tile of that module. The weekend post is a tile of `calendar`, which holds the
games (it began in a module for the games alone, PRD #604), with its own panel entry, its own
permission and so its own grant (ADR 0012 §5).

### 2. Its configuration may be a tab of the module's admin tile

The admin-only configuration of such a tile may be a tab in the module's existing admin tile. It
does not have to be a second admin tile. It takes the permission of that admin tile.

### 3. What stays as it was

A second feature with data of its own is still its own module. A real dependency between two
modules still waits for the decision record that ADR 0012 §7 asks for.

## Example

Example Club's office is granted the weekend post and not the game schedule. It opens the tile and
reads next weekend's days there. An admin sets how the post looks under Calendar settings, on the
tab "Weekend post", beside the sources.

## Consequences

- Positive: a new way to show data needs no contract between modules.
- Positive: an admin finds everything about the games in one place.
- Positive: the tile's grant is still its own, so who may make the post is decided apart from who
  may read the schedule.
- Negative: a variant cannot build the calendar without the weekend post; it can only leave the tile
  off or without grants.
- Negative: should the weekend post get data of its own, moving it out of `calendar` means moving
  its settings.

## Edits made in other documents (2026-12-24)

- ADR 0012: header line.
- The games module's README: the tile, the permission, the route and the page. They are in
  `tiles/calendar/README.md` since PRD #604.
