# Module: teams

A club's teams, who coaches them and when they practise, read from its Svenskalag website.

So far the module has the settings of that source, on the Svenskalag tab of `teams-admin`, and
the command that imports the teams on the club's team list. The teams' own pages are not read yet,
and there is no page for members.

## Tiles

| Id | Title | Icon | Page | Who gets it by default |
|---|---|---|---|---|
| `teams-admin` | Teams settings | `users-round` | `/teams/admin` | admins only; hidden |

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `teams.configure` | read and save the settings of the source, and sync | logged in | `teams-admin` |

## Data

Schema `teams`:

| Table | Columns |
|---|---|
| `source` | at most one row: `kind` (`svenskalag`), `address`, `coach_headings`, `other_headings`, `pause_ms`, `updated_at` |
| `team` | `id`, `name`, `origin` (`svenskalag` or `manual`), `source_ref` (the path of the team's page; empty for a manual team; unique), `group_heading`, `status` (`active`, `delisted` or `removed`), `position` (the place in the team list) |
| `run` | the last 20 syncs: `id`, `started`, `ended`, `started_by` (the user's id only), `status` (`running`, `done`, `done_with_errors`, `failed` or `interrupted`), `added`, `updated`, `errors`; and `fetched`, `queue_left`, `current_page` for progress, which nothing writes yet |

A team is known by the path of its page: its `id` stays when its name changes.

Saving the source puts `teams.source.updated` in skali's audit log, without details. A sync that
stores puts `teams.sync.run` there, with the numbers added and updated and no names.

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

## Commands

| Command | Permission | Does |
|---|---|---|
| `skali teams sync [--dry-run] [--json] --as <email>` | `teams.configure` | imports the teams on the team list |

`--dry-run` prints what would change, and stores no team and no run. `--json` prints the result:
`added`, `updated`, and `teams`, each with `change` (`added` or `updated`), `name`, `group` and
`path`. A sync that fails ends the command with a non-zero exit code.

## Sync

- Each team on the list is stored with its name, the group heading it is listed under and the path
  of its page. A team linked twice is stored once. A second sync updates a new name or group.
- A team is a link in the list of teams of a panel. Links of the site's menu, to profiles, to forms
  and to other websites are not imported.
- A team that is no longer on the list is left as it is.
- If the list cannot be fetched, or has no teams, the sync fails and changes nothing.
- One sync at a time, a dry run included: a second is refused with "a sync is already running". A
  run that was cut off is read as `interrupted`.

**Fetching** (ADR 0028). Nothing is fetched but `robots.txt` and the entered address, with the
pause of the source between requests.

- `robots.txt` is read first and followed. If it cannot be read (any answer but success), nothing
  is fetched. A redirect of it is followed only to `/robots.txt` on the same website.
- A redirect of the list is followed, 5 at most, only on the same website: the same host, with or
  without `www.`, over `http` or `https`. When the list leads to another origin, its `robots.txt`
  is read before the list is asked for there.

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
