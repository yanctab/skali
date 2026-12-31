# ADR 0039: a tile reads the sender's name with the address

- Status: Accepted
- Date: 2026-12-30
- Changes: ADR 0033 (§4: `ctx.mail()` gives the sender's name beside the address)

## Context

- ADR 0033 §4 lets a tile read the sender's address alone, to show a mail as it will arrive.
- A mail is from the name and the address, so a preview with the address alone does not show the
  mail as it arrives.

## Decision

- `ctx.mail().sender()` gives the address and, when one is set, the sender's name; nothing when
  mail is not set up. `ctx.mail().sender_address()` stays and gives the address alone.
- Both are settings every recipient of a mail sees, so they are not secret. A tile still cannot
  set them (ADR 0031 §2).

## Consequences

- Positive: a preview shows the sender as the recipient will.
- Negative: a tile reads two of the mail settings instead of one.

## Edits made in other documents

- ADR 0033: header line.
