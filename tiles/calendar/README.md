# Tile: calendar

The club's calendar: every event of its Svenskalag feed. An admin keeps a list of calendar
sources, `skali tick` syncs them daily, and those who are given the sync tile fetch a source with a
button and see its log. Those who are given the club calendar read the events, on its page and over
MCP.

The module is built beside [`games`](../games/README.md), which it is to replace (PRD #604); both
may sync the same feed.

## Tiles

| Id | Title | Icon | Who gets it | On the panel when locked |
|---|---|---|---|---|
| `calendar` | Club calendar | `calendar-days` | granted by an admin, e.g. to all logged-in users | locked |
| `calendar-sync` | Sync calendar | `refresh-cw` | granted by an admin, e.g. to the office group | locked |
| `calendar-admin` | Calendar settings | `calendar-cog` | admins; it is meant to stay without grants | not at all (hidden) |

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `calendar.read` | read the events, seasons and team names | public | `calendar` |
| `calendar.sync` | list the sources and sync them | logged in | `calendar-sync` |
| `calendar.runs.read` | read a source's settings without the calendar address, and its run log | logged in | `calendar-sync` |
| `calendar.configure` | list, add, change and delete sources | logged in | `calendar-admin` |

`calendar-admin` is meant to stay without grants, which is what keeps other users out of
`calendar.configure`.

## The club's timezone

The timezone is global to skali, not this module's. A later PRD makes it an admin setting stored on
the server and read through the module contract. Until then one function gives it,
`Europe/Stockholm`. "Today", the sync window and the times of the run log use it. A source's own
`timezone` setting is only for reading the feed's local times.

## Seasons

A season is a half year, computed and never stored: `VT-26` is 1 January to 30 June 2026, and
`HT-26` is 1 July to 31 December. Only the two-digit names of 2000 to 2099 exist.

## Data

Schema `calendar`:

| Table | Columns |
|---|---|
| `source` | `id`, `name` (unique), `kind` (`svenskalag`), `settings` (`jsonb`: `url`, `team_suffix`, `cup_words`, `practice_words`, `timezone`), `sync_daily` (true unless set), `created_at`, `updated_at` |
| `event` | `id` (stays while the source's uid does), `origin` (`svenskalag` or `manual`), `source_id` (empty for `manual`; deleted with the source), `source_ref` (the uid; empty for `manual`; unique per source), `kind` (`match`, `cup`, `practice` or `event`), `status` (`scheduled` or `cancelled`), `team` (empty for a club event), `title`, `home`, `away`, `series`, `starts_at`, `ends_at`, `all_day`, `gathers_at`, `venue`, `description`, `created_by` (the user's id, of a `manual` event only, ADR 0016), `synced_at` (empty for `manual`), `created_at`, `updated_at` |
| `run` | `id`, `source_id` (deleted with the source), `trigger` (`manual` for the button, `cli` for the command, or `schedule` for the tick), `actor_user_id` (the user's id only, ADR 0016; empty for the tick), `started_at`, `finished_at`, `result` (`ok`, `failed` or `stopped`), `added`, `updated`, `cancelled`, `deleted`, `error` |

Nothing adds `manual` events yet; the sync is already kept away from them.

Adding, changing and deleting a source put `calendar.source.created`, `calendar.source.updated` and
`calendar.source.deleted` in skali's audit log, and a sync that a user starts puts
`calendar.source.synced` there, whatever its result. Each has the source's id as target and its
kind as the only detail. A dry run, a sync that is refused before it becomes a run and a sync by
the tick leave no entry.

## Sources

A source has a name, a kind with its settings, and whether it syncs daily. `svenskalag` is the only
kind.

| Setting | Means |
|---|---|
| `url` | the calendar address. `webcal://` is stored as `https://`; any other scheme is refused |
| `team_suffix` | what the source adds to a team's name, such as the club's |
| `cup_words` | plain words that mark an event as a cup, to be found in its title ignoring case; a comma parts two words |
| `practice_words` | the same for a practice; `träning` unless set |
| `timezone` | the timezone of the calendar's local times, `Europe/Stockholm` unless set |

The address can carry a private key. It is not put in the audit log, in logs or in error messages,
and the commands do not print it. The settings form shows it, to those with `calendar.configure`.
The sync page is not given it, by anyone's login.

Deleting a source takes its imported events and its run log with it, for good. Nothing of other
sources is touched, and `manual` events never are. A source whose sync is running is not deleted.

## What a real feed shows

One club's feed was fetched and read by hand on 2026-12-26, and is not kept in the repo. The
reading rules rest on this:

- 2,644 events, 1.3 MB, covering about 18 months ahead;
- no recurrences (no `RRULE` on any event; the only ones are in the `VTIMEZONE` block): every
  practice is its own event, and uids are unique;
- no all-day events: cups are timed too;
- every event is `STATUS:CONFIRMED`. A cancellation is a separate event, such as "Ingen träning …",
  and stays an ordinary event;
- every title ends in `// <group> - <club>`, and club-wide ones in `// <club>`. Groups are not
  always teams (a school, fitness, camps); they are taken as teams all the same;
- a description starts with `Samling: kl HH:MM` and ends with a footer of Svenskalag's.

The words of the footer were not written down. It is taken to start at the first line that names
`svenskalag.se`; this is to be checked against a real feed.

## Reading a Svenskalag calendar

| Of an event | Comes from |
|---|---|
| kind | the first that holds: `cup` when the title contains a cup word; `match` when it starts with `Match`; `practice` when it contains a practice word; else `event`. Words are found ignoring case, so "Träningsmatch" and "Ingen träning …" are practices |
| team | the text after the last `//` in the title, without the team suffix at its end, nor the hyphen that joins them. An empty team, or a title without `//`, is a club event |
| title | the text before that `//` |
| home, away, series | a title `Match: A - B (series)` |
| status | `cancelled` for `STATUS:CANCELLED`, else `scheduled` |
| start, end | times ending in `Z` are UTC, all others are in the source's timezone, whatever zone they name. `VALUE=DATE` is all day. A missing end, or one before the start, is an hour after the start, or a day for an all-day event |
| gathering | `Samling: kl HH:MM` or `Samling: <place>, kl HH:MM` in the first line of the description, on the day of the event; else the start |
| venue | the location |
| description | the description without the footer and without links |
| reference | the uid |

An event is kept when the day it starts is in the **window**: from 30 days before the club's today,
with no end. Skipped, and said so, are events without a readable start or a uid, events with the
uid of an earlier one, and events that repeat (`RRULE`): "recurrence not understood". A local time
that the clock skips is read an hour later, and one that occurs twice as the first of the two.
Links are left out of titles, venues and descriptions, as the feed can hold its own address.
Descriptions are free text of many people: they are stored, and never written to a log or printed.
A feed that is cut off or not UTF-8 is refused.

## Fetching

A sync without a saved file fetches the source's address:

- over `https` only, also after a redirect, with at most 5 redirects and no `Referer`;
- within 60 seconds for the whole fetch, the answer's body included;
- with `User-Agent: skali-calendar/<version>`;
- reading at most 20 MB, counted as it arrives. Nothing is asked for compressed, and nothing is
  unpacked.

Only a 2xx answer is taken. Anything else, and an answer that is not a whole calendar, is a
`failed` run that changes nothing. Why a fetch failed is said in fixed words: no run, answer, log
line, audit entry or command output holds the address or a redirect's target. The server's
certificate is checked against the root certificates built into the program.

## Sync

A sync reads the feed of one source and brings that source's imported events up to date in one
transaction, together with the run that records it. An event is known by its uid. Events of other
sources and `manual` events are neither counted nor touched.

| The feed, against the stored events | The sync |
|---|---|
| a uid that is not stored | adds the event |
| a stored uid with other values | updates the event, which keeps its id |
| a stored event that is now `STATUS:CANCELLED` | marks it `cancelled`, and counts it as cancelled rather than updated |
| nothing for a stored one in the window | deletes it |
| an event that is skipped | leaves the stored event as it is |

Stored events from before the window are never deleted. A sync that would delete more than half of
the source's events stored in the window changes nothing and is logged as `stopped`, with the
counts of what it would have done, unless it is confirmed. A feed that cannot be had or parsed, and
a write that fails, change nothing and are logged as `failed`.

One sync of a source runs at a time: a second one is refused and leaves no run. A sync started on
the page runs to its end also when the page is closed.

## Scheduled syncs

`skali tick` (`just tick <variant>`) syncs every source with `sync_daily` on, once at each tick, as
the system, with the trigger `schedule` and never confirmed. A deployment runs it once a day (see
[Running the tick](../../README.md#running-the-tick)), so a `failed` or `stopped` sync is tried
again the next day. A source with `sync_daily` off is synced only by hand.

The exit code is zero also when a sync failed or stopped, which the run log records, and when a
source was passed over because its sync was running. It is non-zero when the database refuses a
source's sync or the sources cannot be read, after the other sources have had their turn.

## API

Under `/api/modules/calendar`. Refusals are 400, 401, 403, 404 or 409 with `{"reason": "..."}`.

A source is written as `{"name", "sync_daily", "kind": "svenskalag", "url", "team_suffix",
"cup_words", "practice_words", "timezone"}`. Left out, `sync_daily` is true, the practice words are
`träning`, the timezone is the default and the rest is empty.

| Route | Permission | Answers |
|---|---|---|
| `GET /admin/sources` | `calendar.configure` | `200 {"sources": [...]}`, by name: each as above with `id` and `events`, the number of its stored events |
| `POST /admin/sources` | `calendar.configure` | `201` with the source; `400 {"reason": "name_empty"}`, `"url_not_https"`, `"timezone_unknown"` or `"source_invalid"` (not of this shape); `409 {"reason": "name_taken"}` |
| `PUT /admin/sources/{id}` | `calendar.configure` | replaces the source: `200` with it; refused as above, and `404 {"reason": "source_unknown"}` |
| `DELETE /admin/sources/{id}` | `calendar.configure` | `204`; `404 {"reason": "source_unknown"}`; `409 {"reason": "sync_running"}` |
| `GET /sync/sources` | `calendar.sync` | `200 {"sources": [{"id", "name", "sync_daily"}], "is_admin"}` |
| `GET /sync/sources/{id}` | `calendar.runs.read` | `200 {"id", "name", "sync_daily", "source", "runs"}`, `source` being `{"kind", "team_suffix", "cup_words", "practice_words", "timezone"}`, without the address, and `runs` the last ten, the latest first; `404 {"reason": "source_unknown"}` |
| `POST /sync/sources/{id}` with `{"confirm": false}` | `calendar.sync` | fetches and syncs the source: `200` with the run, whether its `result` is `ok`, `failed` or `stopped`; `409 {"reason": "sync_running"}`; `404 {"reason": "source_unknown"}`. `confirm` lets it delete more than half. The counts of a `stopped` run are of what it did not do |

A run is `{"id", "trigger", "started_at", "finished_at", "result", "added", "updated",
"cancelled", "deleted", "error"}`, its times in the club's timezone.

### Reading events

| Route | Permission | Answers |
|---|---|---|
| `GET /events` | `calendar.read` | `200 {"events": [...], "more"}`, the earliest first |
| `GET /seasons` | `calendar.read` | `200 {"seasons": [{"name", "starts_on", "ends_on", "teams"}]}`: every half year that has an event, the newest first, with the team names in it, sorted. An event that lasts into a second half year counts in both |
| `GET /teams` | `calendar.read` | `200 {"teams": [...]}`: the distinct team names on stored events, sorted |

An event is `{"id", "origin", "kind", "status", "team", "home", "away", "series", "title",
"starts_at", "ends_at", "all_day", "gathers_at", "venue"}`, its times in the club's timezone. The
description is not given: it is free text of many people.

`GET /events` takes these parameters, and gives the events that match all of them:

| Parameter | Lists |
|---|---|
| `team`, any number of times | those teams' events, ignoring case, and the club events |
| `club=false` | no club events; `true` unless said |
| `kind`, any number of times | `match`, `cup`, `practice` or `event` |
| `origin` | `svenskalag` or `manual` |
| `from`, `to` | the events on a day from the one to the other, both included, as `2027-08-31`. An event is on every day from its start to its end |
| `season` | the same for the days of a season, such as `HT-26`, within `from` and `to` |
| `before` | the events that ended before that day; a page of them is taken from the latest back, and still listed the earliest first |
| `limit`, `offset` | a page: at most `limit` events (1 to 200; all without it) after passing over `offset`. `more` says whether there are more beyond it, in the direction of the paging |

A parameter that cannot be read is `400` with `date_invalid`, `season_invalid`, `kind_invalid`,
`origin_invalid`, `club_invalid`, `limit_invalid` or `offset_invalid`.

## Commands

| Command | Permission | Does |
|---|---|---|
| `skali calendar source list` | `calendar.configure` | the sources, by name, without their addresses |
| `skali calendar source add <name> --url <address> [--team-suffix] [--cup-word]… [--practice-word]… [--timezone] [--sync-daily true\|false]` | `calendar.configure` | adds a source |
| `skali calendar source edit <name>` with any of those options and `[--name <new>]` | `calendar.configure` | changes what is given; the rest stays |
| `skali calendar source remove <name> [--yes]` | `calendar.configure` | with `--yes` deletes the source; without it says what would go |
| `skali calendar sync <name> [--file <feed>] [--dry-run] [--confirm] [--json]` | `calendar.sync` | syncs the source from its address, or from a saved file; `--dry-run` writes nothing and prints what would change |

`source list`, `source add`, `source edit` and `source remove` take `--json`.

## Jobs

The tick: see [Scheduled syncs](#scheduled-syncs).

## Pages

| Route | Tile | Shows |
|---|---|---|
| `/calendar` | `calendar` | the club calendar, see [The calendar page](#the-calendar-page) |
| `/calendar/admin` | `calendar-admin` | the Sources tab: the sources, with add, change and delete |
| `/calendar/sync` | `calendar-sync` | each source with "Sync now", whether it syncs daily and its last runs |

## The calendar page

The events in a list, grouped by day, each row led by its time and marked with its team, its kind
and, for a `manual` event, "Added in skali". A cancelled event is struck through and marked. The
list starts today and reads 50 events at a time: "Show later events" reads on, and "Earlier" reads
back.

Under "Filters" are the teams, the season, the kinds, where an event was added and whether club
events show. Nothing ticked shows everything. A season that is over is listed from its first day.
The filters are not saved yet.

## MCP

Two read-only tools, both taking `calendar.read`. An anonymous caller has them only when `calendar`
is granted to the public.

| Tool | Arguments | Gives |
|---|---|---|
| `list_events` | all optional: `team` and `kind` (arrays), `from`, `to`, `season`, `origin`, `club` (a boolean) and `limit` (50 without it, from 1 to 200) | the events, the earliest first, as [the API](#reading-events) gives them, with `id` and `origin` |
| `list_calendar_teams` | none | the team names, sorted |

The filters work as those of `GET /events`. Without `season` and `from` the list starts today, so
that an LLM asking for what is on is not given last year's.
