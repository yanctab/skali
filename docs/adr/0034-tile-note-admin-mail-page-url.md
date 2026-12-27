# ADR 0034: A tile may put a note on its card, mail the admins and link to its pages

- Status: Accepted
- Date: 2026-12-27
- Changes: ADR 0012 (§2: the contract also holds a tile's note, and the context gives a page's
  address), ADR 0031 (§2: the mail call also sends to the admins)

## Context

- PRD #752 moves the making and sending of the weekend post into its own tile, and holds the
  weekly mail when its picture cannot be made. Three of its needs are not in the contract today:
  - **The card says something about the tile.** The Weekend post card is to show "Sent for 2–3
    January", or "Weekly mail held". A `Tile` is static (id, title, description, icon,
    permission, route, visibility). The panel's `Card` draws the tile's state (locked, needs
    login) and, in the edit view, its access badge, but nothing a tile says about itself.
  - **The admins are told.** A held weekly mail is mailed to a list, or to every admin when the
    list is empty. A tile gets display names by user id (ADR 0022), never mail addresses, and
    cannot list who is an admin.
  - **A mail links to a page.** The held mail links to the Weekend post page. The server knows
    `SKALI_PUBLIC_URL` and uses it for its own links (set-up and password links); a tile does not
    get it.
- The developer chose on 2026-12-27, from the questions in PR #766, the recommendation on all
  three, in one record.

## Decision

### 1. A tile's note on its card

A module may give a tile a note: a short line about the tile itself, drawn on its card on the
panel.

```rust
Module::new("calendar")
    .tile_note("weekend-post", weekend_post_note)

async fn weekend_post_note(ctx: Ctx) -> Option<TileNote>

pub struct TileNote {
    pub text: String,   // one short line, in the language in force (ADR 0032)
    pub tone: NoteTone, // Neutral or Attention
}
```

- **The server reads it when it builds the panel**, with the `Ctx` of the person who looks at
  the panel, and puts it into the panel's answer as `note` on the tile (`PanelTile`). The panel
  draws it at the foot of the card, as a badge, in the attention colour for `Attention`. In the
  edit view the card keeps its access badge, and the note is not shown.
- **Only for a tile that is usable by that person.** The server calls the hook only when the
  tile's state for them is "available" and the tile is on their panel. A locked tile, one that
  needs a login, and one that is switched off get no note, and their hook is not called.
- **Who sees a note on a tile granted to the public.** Everyone the tile is usable by, so a
  visitor who is not logged in too, gets the hook called with their own context: an `Actor` that
  is a visitor. The note must say only what that person may know. The hook decides that itself,
  with `ctx.authorize` on the action the note is about, and returns `None` otherwise. The
  weekend post's note is about sending, so it is shown only to those who hold
  `calendar.post.send` (logged in). A visitor sees the card with no note.
- **A note never holds up or breaks the panel.** The server calls the hooks of a panel at the
  same time, each with a time limit of 200 ms. A hook that is slower, fails, or panics gives no
  note: the card is drawn without one, the panel's answer is the same as without the hook, and
  the server logs a warning with the module and tile, never the text. The panel's own time is
  at most the slowest hook's limit. A note longer than 60 characters is cut, with an ellipsis.
- **A note is read fresh each time** the panel is read. Nothing is stored. A hook that needs its
  own reads keeps them small, since it runs for every visit to the panel.
- A hook is not a route: it has no URL and no permission of its own, and it cannot be called from
  outside. It is part of the module's descriptor, as the tick is.

### 2. Mailing the admins

```rust
ctx.mail().send_to_admins(MailToAdmins {
    subject: String,
    text: String,
    attachments: Vec<Attachment>,
}).await -> Result<usize, MailError>
```

- **skali sends one mail to each admin's address**, with the same rules as `send` (ADR 0031 §2
  and §3): From and Reply-To are the configured sender, plain text, attachments up to 10 MB.
- **The tile never sees who the admins are.** It gets the number of admins the mail reached. A
  failure for one admin is not given back by address; it is logged by skali, without the
  address, as a failure of `send` is.
- An admin is a user skali counts as an admin, who may do everything (ADR 0011). With no admin, nothing is sent and the
  number is 0. When there are more than 50, the first 50 by user id get it.
- The outer error is that of `send`: mail is not configured, or the mail is not valid. MCP tools
  are refused as for `send` (ADR 0031 §2).

### 3. The address of a page

```rust
ctx.page_url("/calendar/weekend-post") -> String
```

- The public address, `SKALI_PUBLIC_URL`, joined with a route of the frontend, with no doubled or
  missing `/`. It is for links in a mail or another message that leaves skali.
- The route is the tile's own page, as its `Tile::route` names it, or one under it. skali does
  not check that the route exists.
- In a context with no public address set (a test, `just dev` without it), it gives the route
  alone. `skali-testing` sets a fixed address, `https://skali.example.org`, so that a test can
  compare whole links.

### 4. Which slices build it

W7 of PRD #752 (#763) builds §1, with the weekend post's note. W8 (#764) builds §2 and §3, with
the held weekly mail. Neither is built before.

## Consequences

- Positive: a tile can say on its card what needs attention, without a second request per card
  and without a route of its own for it.
- Positive: a tile can reach the admins without learning their addresses.
- Positive: a tile's links in mails are right in every deployment, without the tile reading the
  configuration.
- Negative: the panel's answer depends on module code. The time limit and the fallback keep a
  slow or failing hook from showing, but a hook that is always slow makes every panel up to
  200 ms slower.
- Negative: the contract grows by three calls (ADR 0012 asks it to stay small). Each is narrow,
  and each has a tile that needs it now.

## Edits made in other documents (2026-12-27)

- ADR 0012: header line; note in §2 that the contract also holds a tile's note and the context
  gives a page's address.
- ADR 0031: header line; note in §2 that the mail call also sends to the admins.
