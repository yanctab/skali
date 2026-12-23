# Tile: games

What the tile is for, in one or two sentences.

## Tile

- Id: `games`
- Title:
- Icon: (optional)
- Who gets it by default: admins only, until an admin grants it; it may be granted to the
  public (its rule is public)

## Actions and permissions

| Action | Allows | Rule |
|---|---|---|
| `games.read` | see the tile | public |

## Data

None.

## API

Under `/api/modules/games`. Refusals are 401, 403 or 404 with `{"reason": "..."}`.

| Route | Permission | Answers |
|---|---|---|
| `GET /about` | `games.read` | `200 {"tile": "games"}` |

## Jobs

None.

## Settings

None.

## Pages

In `frontend/` (ADR 0014).

| Route | Tile | Page |
|---|---|---|
| `/games` | `games` | what `GET /about` answers |

## MCP

None.
