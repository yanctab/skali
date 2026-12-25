# Module: teams

A club's teams, who coaches them and when they practise, read from its Svenskalag website.

So far the module has the settings of that source, on the Svenskalag tab of `teams-admin`.
Nothing is fetched yet, and there is no page for members.

## Tiles

| Id | Title | Icon | Page | Who gets it by default |
|---|---|---|---|---|
| `teams-admin` | Teams settings | `users-round` | `/teams/admin` | admins only; hidden |

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `teams.configure` | read and save the settings of the source | logged in | `teams-admin` |

## Data

Schema `teams`:

| Table | Columns |
|---|---|
| `source` | at most one row: `kind` (`svenskalag`), `address`, `coach_headings`, `other_headings`, `pause_ms`, `updated_at` |

Saving the source puts `teams.source.updated` in skali's audit log, without details.

**Personal data.** A coach's name is personal data that is not tied to an account: deleting an
account (ADR 0016) does not remove it. It goes when the team page no longer has it, or by hand.
No coach is stored yet.

## API

Under `/api/modules/teams`. Refusals are `{"reason": "..."}`.

| Route | Permission | Answers |
|---|---|---|
| `GET /admin/source` | `teams.configure` | `200 {"source": ..., "defaults": ...}`; `source` is null until one is saved, `defaults` is what the form starts from |
| `PUT /admin/source` | `teams.configure` | `200` with the source as saved; `400` with a reason |

| Reason | Means |
|---|---|
| `address_invalid` | the address is not a full `http` or `https` URL |
| `coach_headings_empty` | there is no coach heading |
| `heading_in_both` | a heading is in both lists; case and a colon at the end do not matter |
| `source_invalid` | the body is not a source, such as one with a negative pause |

## Jobs

None.

## Settings

One source per deployment. Spaces around the values and blank lines are removed on save.

| Setting | JSON | Default |
|---|---|---|
| Address of the team list: the full URL of the page that lists the teams, such as `https://club.example/our-teams` | `address` | none; no path is assumed |
| Coach headings, one a line | `coach_headings` | `Tränare`, `Assisterande tränare`, `Coacher`, `Ledare` |
| Other headings, one a line: they end a list of coaches, and the people under them are not stored | `other_headings` | `Kontaktperson`, `Administratör`, `Information` |
| Pause between requests, in milliseconds | `pause_ms` | `1500` |

A saved source keeps its own headings when the defaults change.

The User-Agent is no setting: it is `skali-crawler/<version> (+<address>)`.

## Pages

In `frontend/` (ADR 0014).

| Route | Tile | Page |
|---|---|---|
| `/teams/admin` | `teams-admin` | the Svenskalag tab: the form for the settings |

## MCP

None.
