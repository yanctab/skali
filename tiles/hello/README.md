# Tile: hello

The demo tile. It shows that a build of skali runs and that the panel lists its tiles. It is
also the smallest example of what a tile is.

## Tiles

One module with two tiles that share one table: a tile for whoever is given it, and a tile
for the admin's configuration (ADR 0012).

| Id | Title | Icon | For | Shown to those who may not use it |
|---|---|---|---|---|
| `hello` | Hello | `hand` | whoever the admin grants it to; it may be granted to the public (its rule is public, ADR 0011) | as locked |
| `hello-admin` | Hello settings | `settings` | admins; it is meant to stay without grants | not at all (hidden) |

## Actions and permissions

| Action | Allows | Rule | Belongs to tile |
|---|---|---|---|
| `hello.read` | read the greeting | public | `hello` |
| `hello.write` | set the greeting | logged in | `hello-admin` |

`hello.write` is open to any logged-in user by rule on purpose: what keeps other users out is
that `hello-admin` is not granted to them.

## Data

One table, `greeting`, created by migration 1 (`0001_create_greeting.sql`) in the tile's own
schema, `hello`:

| Column | Type | Meaning |
|---|---|---|
| `id` | integer, primary key | the greeting's number |
| `text` | text, required | what the greeting says |
| `created_at` | timestamp with time zone, defaults to now | when it was added |

The newest row is the current greeting; setting a greeting adds a row, so earlier ones are
kept. With no row the greeting is "Hello".

## API

Under `/api/modules/hello`. Refusals are 401, 403 or 404 with `{"reason": "..."}`.

| Route | Permission | Answers |
|---|---|---|
| `GET /greeting` | `hello.read` | `200 {"text": "..."}` |
| `GET /admin/greeting` | `hello.write` | as `GET /greeting`; the settings page reads it, so that it is refused to whoever may not set the greeting |
| `PUT /greeting` with `{"text": "..."}` | `hello.write` | `204`; `400 {"reason": "text_empty"}` or `"text_too_long"` (over 200 characters). Surrounding spaces are removed |

## Jobs

None.

## Settings

None.

## Pages

In `frontend/` (ADR 0014).

| Route | Tile | Page |
|---|---|---|
| `/hello` | `hello` | the current greeting |
| `/hello/admin` | `hello-admin` | a form that changes the greeting and shows why a change is refused |

The pages' texts are in `frontend/src/texts/`, one file per language, in English and Swedish
(ADR 0032). `en.ts` is the master; `index.ts` joins them as `helloTexts`.

## MCP

None.
