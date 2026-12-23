# Tile: games

The games of a club's seasons. So far an admin creates the seasons; importing their games is
still to come.

## Tiles

| Id | Title | Icon | Who gets it | On the panel when locked |
|---|---|---|---|---|
| `games-admin` | Games settings | `calendar-cog` | admins; it is meant to stay without grants | not at all (hidden) |

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `games.configure` | list and create seasons | logged in | `games-admin` |

`games.configure` is open to any logged-in user by rule on purpose: what keeps other users out
is that `games-admin` is not granted to them.

## Data

A season is half a year: spring is 1 January to 30 June, autumn 1 July to 31 December. Schema
`games`:

| Table | Columns |
|---|---|
| `season` | `id`, `name` (unique), `half` (`spring` or `autumn`), `year`, `starts_on`, `ends_on`, `created_at`, `updated_at` |

Creating a season puts `games.season.created` in skali's audit log, with the season's id as
target and no details.

## API

Under `/api/modules/games`. Refusals are 400, 401, 403, 404 or 409 with `{"reason": "..."}`.

| Route | Permission | Answers |
|---|---|---|
| `GET /admin/seasons` | `games.configure` | `200 {"seasons": [{"id", "name", "half", "year", "starts_on", "ends_on"}]}`, the latest first |
| `GET /admin/seasons/defaults?half=&year=` | `games.configure` | `200 {"name", "starts_on", "ends_on"}`, the name being `VT-<yy>` or `HT-<yy>`; `400 {"reason": "year_invalid"}` |
| `POST /admin/seasons` with `{"half", "year", "name"}` | `games.configure` | `201` with the season; `400 {"reason": "name_empty"}` or `"year_invalid"` (outside 2000 to 2099); `409 {"reason": "name_taken"}`. Spaces around the name are removed |

## Commands

`just run <variant> games ...`, or `skali games ...`. They call the same functions as the routes,
as the user given with `--as <email>`, and need an active account with the permission.

| Command | Permission | Does |
|---|---|---|
| `games seasons list [--json]` | `games.configure` | prints the seasons with their dates, the latest first |
| `games seasons add --half spring\|autumn --year <year> [--name <name>] [--json]` | `games.configure` | creates a season, named `VT-<yy>` or `HT-<yy>` unless `--name` says otherwise, and prints it |

`--json` gives JSON on stdout. A refused or failed command says why on stderr and exits non-zero.

## Jobs

None.

## Settings

None.

## Pages

In `frontend/` (ADR 0014).

| Route | Tile | Page |
|---|---|---|
| `/games/admin` | `games-admin` | the seasons with their dates, and a form for a new one: half and year give the dates and pre-fill the name; shows why a season is refused |

## MCP

None.
