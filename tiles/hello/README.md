# Tile: hello

The demo tile. It shows that a build of skali runs and that the panel lists its tiles. It is
also the smallest example of what a tile is.

## Tile

- Id: `hello`
- Title: Hello
- Icon: `hand`
- Who gets it by default: admins only; it becomes public when an admin grants it to the public
  (its rule is public, so that grant is allowed, ADR 0011)

## Actions and permissions

| Action | Allows | Rule |
|---|---|---|
| `hello.read` | see the tile | public |

## Data

One table, `greeting`, created by migration 1 (`0001_create_greeting.sql`) in the tile's own
schema, `hello`:

| Column | Type | Meaning |
|---|---|---|
| `id` | integer, primary key | the greeting's number |
| `text` | text, required | what the greeting says |
| `created_at` | timestamp with time zone, defaults to now | when it was added |

The tile does not read or write the table yet.

## API

None.

## Jobs

None.

## Settings

None.

## Pages

None.

## MCP

None.
