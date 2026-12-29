# ADR 0022: A module can ask for users' display names

- Status: Accepted
- Date: 2026-12-24
- Changes: ADR 0012 (§2: what the contract holds)
- Revised by: ADR 0037 (a tile can also list the users and register one)

## Context

- A module that records who did something stores the user's id only (ADR 0016 §6, ADR 0018 §4).
- A person reading a run history needs a name, not a number. A module depends on
  `skali-module-api` only and never reads the platform's user tables, so it cannot find one itself.

## Decision

- The context gets one read-only lookup, `Ctx::display_names`: user ids in, a display name for each
  out, all of them in one query.
- **An id with no account has the neutral label `a deleted account`**, never an error. This covers a
  deleted account (ADR 0016) and an id that never existed. A disabled account keeps its name.
- It gives names only: no email, group or other data. There is no lookup the other way and no list
  of users.
- **A module resolves a name when it shows it and does not store it**, so that deleting an account
  leaves no name behind.
- The lookup checks no permission of its own. The route or command that shows the names is guarded
  like any other, and decides who sees them.

## Consequences

- Positive: histories name people, and a deletion takes effect in them at once.
- Negative: any module code can learn the name behind any user id. A build holds only the modules
  it was compiled with, so this is accepted.
