# ADR 0011: Admin grants decide tile access

- Status: Accepted
- Revised by: ADR 0017 (a tile can be granted to a single user)
- Date: 2026-12-21
- Changes: ADR 0002 (what a permission rule decides), ADR 0005 (permissions, global roles),
  ADR 0010 (who may use a tile)

## Context

- ADR 0002 and ADR 0005 let a tile declare a rule per action (`Public`, `LoggedIn`, `Role`,
  `Scoped`) and read as if the rule alone decides who may use the action. ADR 0010 then made the
  admin the one who gives tiles to users and groups. Both cannot be the gate.
- A build must not expose a tile to the world just because its author declared it public. The
  demo tile declares a public rule and was shown to every visitor.
- Access is denied by default (AGENTS.md).

## Decision

- **Grants are the gate.** A tile is available to a visitor only when the admin has granted it to
  them: to them directly, to a group they are in, to all logged-in users, or to the public. With
  no grant, nobody but an admin may use the tile.
- **Declared rules bound the actions inside a granted tile.** A tile's permissions (`Public`,
  `LoggedIn`, `Role`, `Scoped`) still say who may do each action, but only for visitors who have
  the tile. A rule never opens a tile that is not granted.
- **An admin may do everything.** Admins see every tile as available and may use every action.
- **A public grant requires the availability rule to be `Public`.** A tile whose `available_with`
  permission is not `Public` cannot be granted to the public, so an admin cannot expose by
  mistake what the tile author kept private.
- **Groups are the global roles.** Apart from the built-in admin flag, a global role is a group
  that the admin creates; there is no other kind of global role.
- **The panel answers per visitor.** A tile is `available`, `login_required` (anonymous visitor)
  or `not_permitted` (logged in without a grant). Hidden tiles are left out for whoever may not
  use them. This is display only; the backend checks every call.
- **The demo tile is admin-only until granted.** `hello` declares a public rule, so an admin can
  grant it to the public; until then only admins see it as available.

## Consequences

- Positive: deny by default holds for every tile, including ones from a variant repo.
- Positive: what a visitor can reach is visible in one place, the grants, not spread over rules.
- Negative: a fresh deployment shows no tile as available to anyone but admins until they grant
  them.
- Negative: tile authors cannot make a tile public by declaring it; they declare what is
  possible, and the admin decides.
