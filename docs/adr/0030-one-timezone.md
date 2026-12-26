# ADR 0030: One timezone for skali

- Status: Accepted
- Date: 2026-12-26
- Changes: ADR 0012 (§2: the contract also holds the timezone), ADR 0017 (§4: the timezone is a
  platform setting beside the look), ADR 0018 (§2: the tick's schedule stays a deployment value).
  See "Edits made in other documents" at the end.

## Context

- skali has no timezone of its own. Each place that needs "today" or a local time picks one, and
  the calendar module has a stand-in function that gives `Europe/Stockholm`, because the timezone
  is global to skali and not a module's.
- A club in another timezone cannot use skali correctly, and a tile author has nowhere to ask what
  "today" is. Every new tile would bring its own setting or its own fixed zone, and they would
  drift apart.
- The contract is kept small (ADR 0012), so what it gets takes a decision record.
- In a deployment the daily tick is a CronJob, and the timezone its schedule is read in is a value
  of the Helm chart, `tick.timeZone`. A CronJob cannot read the database.

## Decision

### 1. The timezone is a platform setting

- skali has **one timezone**. It is a setting of the platform, stored by the platform next to the
  theme (ADR 0017 §4).
- An admin sets it on a **General** admin page, or with
  `skali settings timezone [<name>] --as <admin>`.
- It is checked against the tz database.
- It is **`Europe/Stockholm` until set**.
- Setting it is audited as `settings.timezone_set`, with `from` and `to`.

### 2. A module reads it through the contract

- The contract gets `Ctx::timezone(&self) -> chrono_tz::Tz`, in routes, commands, tools and the
  tick.
- **There is no cache.** The server reads the one settings row whenever it builds a `Ctx`. That is
  one small query, and a second replica never sees a stale zone. The theme is not cached either.

### 3. The tick's schedule stays a deployment value

- When the tick runs is set by the deployment, in Helm `tick.schedule` and `tick.timeZone`,
  because a CronJob cannot read the database. The admin setting does not change it.
- `tick.timeZone` **should match the admin setting**. The chart and the README say so.
- A later `/skali:check` warns when the two differ.

## Consequences

- Positive: an admin sets the timezone in one place, and every tile can tell "today" and local
  times by it.
- Positive: a tile needs no timezone setting of its own.
- Positive: a change applies to every replica at once, with no cache to clear.
- Negative: the contract grows, and depends on `chrono-tz`.
- Negative: building a `Ctx` costs one more query.
- Negative: the timezone is set in two places, the admin setting and `tick.timeZone`. Until
  `/skali:check` compares them, nothing says when they differ.
- Negative: a module id may no longer be `settings`, the name of the new command and the first
  part of its audit action (ADR 0018 §1).

## Edits made in other documents

- ADR 0012: header line; §2 the context also gives the timezone.
- ADR 0017: header line; §4 the timezone is a platform setting beside the look.
- ADR 0018: header line; note in §2 that the tick's schedule stays a deployment value and that the
  tick has the timezone.
- `deploy/chart/values.yaml`: the comment on `tick.timeZone`.
- `README.md`: "Running the tick".
