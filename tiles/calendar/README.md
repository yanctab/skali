# Tile: calendar

The club's calendar: every event of its Svenskalag feed, and the events added in skali. An admin keeps a list of calendar
sources, `skali tick` syncs them daily and mails the weekend post once a week, and those who are given the sync tile fetch a source with a
button and see its log. Those who are given the club calendar read the events, on its page and over
MCP. Those who are given the team calendar read the events of the teams they pick, with the club
events. Those who are given the game schedule read the matches and cups, on a page and over MCP. Those who are given the weekend post see the days of next weekend and make the post of its home
games.

## Teams

`calendar` needs `teams` in the build (ADR 0036): a variant that lists `calendar` and not `teams`
does not build. It reads the teams, their coaches and each coach's linked user through
`teams.roster` only, never a table of `teams`. A coach that `teams` gives without a name is shown
by the name their user has now.

**A sync waits for the teams.** While `teams` has no team, "Sync now" is refused with "Set up and
sync the teams first" and a link to `teams-admin` to one whose panel gives them that tile (an admin
also when the panel config does not list it); anyone else is told to ask an administrator. The
command `skali calendar sync` is refused the same way, also as a dry run, and the daily sync of the
tick is skipped with a warning in the log. The rest of the tick runs.

**Pairing.** Each team that has an event in the calendar (the team of a feed's title, or of an event
added by hand) is paired with the team of `teams` whose name is the same when only letters and digits
are compared, ignoring case. When no team or more than one has the name, it is unpaired. On the Teams
tab of Calendar settings an admin can choose the team instead, or "No team", also for a team that
its name would pair; the choice is stored, and holds until it is set back to "By name". While the
chosen team is gone from `teams`, the calendar team is unpaired, not paired by its name again, and
the dropdown shows "No team". An unpaired team has no coaches.
Two calendar teams may be paired with the same team, as two calendar names can be one team; both
rows then say so. A choice made with a pointer or in the opened list is saved at once; keys that
move through the closed list save on Enter or on leaving the list, and Escape takes the move back.

## Team colours

Each team of the calendar has one of the kit's sixteen team colours, numbered 1 to 16. A team is
given its colour when it is first seen, in a sync or in an event added by hand: the lowest that no
team has, and once all sixteen are taken the one the fewest teams have. It keeps the colour across
syncs, also while it has no event. An admin changes it on the Teams tab of Calendar settings, where
two teams may be given the same one. The colour is saved as one is picked with the pointer; keys
that move through the list save it only at Enter or on leaving the list, and Escape takes the move
back, as the team list beside it does. The colours are fixed and do not follow the theme.

The colour is a dot beside the team's name: in the team dropdown, on the events in every view, on
the Team row of an event's details and on the Teams tab. Events themselves are grey, whatever their
kind, which a day and a week write on them in small text; club events have no dot. The colours say whose an
event is and nothing else.

The weekend post does not use them: its chips have the two colours of [its look](#the-look).

## Tiles

| Id | Title | Icon | Who gets it | On the panel when locked |
|---|---|---|---|---|
| `calendar` | Club calendar | `calendar-days` | granted by an admin, e.g. to all logged-in users | locked |
| `team-calendar` | Team calendar | `calendar-days` | granted by an admin, e.g. to all logged-in users; it may be granted to the public (its rule is public). It needs no grant of `calendar`, and opens none of its routes | locked |
| `games` | Game schedule | `calendar-days` | granted by an admin, e.g. to all logged-in users; it may be granted to the public (its rule is public). It needs no grant of `calendar`, and opens none of its routes | locked |
| `calendar-sync` | Sync calendar | `refresh-cw` | granted by an admin, e.g. to the office group | locked |
| `calendar-edit` | Edit calendar | `calendar-plus` | granted by an admin, e.g. to the office group | not at all (hidden); it has no page: its holders add, edit and delete in the views of the calendar, which they need a grant of a reading tile for |
| `games-handle` | Handle game changes | `calendar-cog` | those an admin grants it to; an admin too only when granted, to get and handle requests | not at all (hidden); it has no page: its holders [handle the requests](#handling-requests) on the Game schedule, and the [responsible user](#send-request) is one of them |
| `weekend-post` | Weekend post | `image` | granted by an admin, e.g. to those who make the post; it may be granted to the public (its rule is public). It needs no grant of `calendar` | locked |
| `calendar-admin` | Calendar settings | `calendar-cog` | admins; it is meant to stay without grants | not at all (hidden) |
| `weekend-post-admin` | Weekend post settings | `palette` | admins, and those an admin grants it to; it needs no grant of `calendar-admin` or `weekend-post` | not at all (hidden) |

The weekend post is a tile of this module because it only presents the events (ADR 0024). Its
settings are several tabs and include its mail, so they have an admin tile of their own,
`weekend-post-admin`, under `calendar.post.configure`: the tabs Picture, Text and venues, and
Recipients and weekly mail.

The settings used to be tabs of `calendar-admin`. A migration gives `weekend-post-admin` to every
user and group that held a grant of `calendar-admin` then, so that they keep the settings.

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `calendar.read` | read the events, seasons and team names | public | `calendar` |
| `calendar.team.read` | read the events of given teams with the club events, and the seasons and team names | public | `team-calendar` |
| `calendar.games.read` | read the matches and cups, and their seasons and team names | public | `games` |
| `calendar.games.reschedule` | ask for a new time of a game: keep drafts and check suggestions. The caller must also be linked to a coach of one of the game's teams, hold `calendar.games.handle`, or be an admin ([asking for a new time](#asking-for-a-new-time)) | logged in | `games` |
| `calendar.games.handle` | see every sent request, answer it, send the answers to the coaches, ask for any game, and be picked to receive the requests | logged in | `games-handle` |
| `calendar.edit` | add, edit and delete manual events, and mark an event that [may be a game](#may-be-a-game) or take the mark back | logged in | `calendar-edit` |
| `calendar.sync` | list the sources and sync them | logged in | `calendar-sync` |
| `calendar.runs.read` | read a source's settings without the calendar address, and its run log | logged in | `calendar-sync` |
| `calendar.configure` | list, add, change and delete sources | logged in | `calendar-admin` |
| `calendar.post` | read next weekend and its home games as rows of the post, and have the post text written from them | public | `weekend-post` |
| `calendar.post.send` | mail the post from its tile: preview the mail, with the recipients' addresses, send it to yourself or to everyone, and read the last sendings; also with `calendar post send` | logged in | `weekend-post` |
| `calendar.post.configure` | set the weekend post: its background, look, templates and home venues, the recipients, who is told when the mail is held, and the weekly mail, and run `calendar post render` | logged in | `weekend-post-admin` |

`calendar-admin` is meant to stay without grants, which is what keeps other users out of
`calendar.configure`.

## The club's timezone

The timezone is skali's one admin setting, not this module's: `Europe/Stockholm` until an admin
sets another on the General page at `/admin/general` or with
`skali settings timezone <name> --as <admin>`
([ADR 0030](../../docs/adr/0030-one-timezone.md)). The module reads it with `ctx.timezone()` and
uses it for "today", the sync window, next weekend, the times it is given and tells, and a feed's
local times. A source has no timezone of its own. Should the module's tz database not know the
name, `Europe/Stockholm` applies and an error that names it is logged.

After a change of the timezone, a stored time is the same instant as before, told in the new zone.
The next sync of a source reads its feed's local times again, in the new zone, and updates the
events it moves.

## The texts of the pages

The club calendar, the team calendar and the game schedule are in the language in force, with their
views, filters and event form, and so are Sync calendar and the calendar's sources; their texts are
in `frontend/src/texts/`, `en.ts` and `sv.ts`
([ADR 0032](../../docs/adr/0032-interface-language.md)). Titles, team names, venues and the names of
sources are shown as written. Why a sync changed nothing is shown in the language in force too:
the run keeps a code for it (`why`), and its English sentence (`error`), which the command and the
log print. A run from before the code was kept shows the English sentence.

## The language of the weekend post

What the module writes on the server for people to read is in the language in force, which is
skali's and not this module's: the admin's choice on the General page, else the panel config's,
else English ([ADR 0032](../../docs/adr/0032-interface-language.md)). The module reads it with
`ctx.language()` and keeps its texts per language in `backend/src/post/texts.rs`. It decides the
weekend post's mail, the names of days and months in the post text and the picture, the
attachment's file name, and the templates and the subject while none is saved. A saved template or
subject is used as written, whatever the language.

A deployment with no language set gets the post in English; a Swedish club sets `sv` first.

## Seasons

A season is a half year, computed and never stored: `VT-26` is 1 January to 30 June 2026, and
`HT-26` is 1 July to 31 December. Only the two-digit names of 2000 to 2099 exist.

## Data

Schema `calendar`:

| Table | Columns |
|---|---|
| `source` | `id`, `name` (unique), `kind` (`svenskalag`), `settings` (`jsonb`: `url`, `team_suffix`, `cup_words`, `practice_words`), `sync_daily` (true unless set), `created_at`, `updated_at` |
| `event` | `id` (stays while the source's uid does), `origin` (`svenskalag` or `manual`), `source_id` (empty for `manual`; deleted with the source), `source_ref` (the uid; empty for `manual`; unique per source), `kind` (`match`, `cup`, `practice` or `event`), `status` (`scheduled` or `cancelled`), `team` (empty for a club event), `title`, `home`, `away`, `series`, `starts_at`, `ends_at`, `all_day`, `gathers_at`, `venue`, `description`, `created_by` (the user's id, of a `manual` event only, ADR 0016), `synced_at` (empty for `manual`), `game_mark` ([may be a game](#may-be-a-game): `maybe`, `game` or `not_game`, else empty), `created_at`, `updated_at` |
| `saved_filter` | `user_id` (the id only, ADR 0016), `tile_id`, `filter` (`jsonb`, see [The calendar page](#the-calendar-page)), `updated_at`; one row per user and tile |
| `post_image` | `kind` (`background` or `sample`), `bytes`, `content_type`, `size`, `updated_at`; one row per kind |
| `post_settings` | the settings of the weekend post, at most one row (`id` is 1): `home_venues` (names), `post_template`, `line_template`, `day_template` (each empty until saved, which means the default), `look` (`jsonb`, see [The look](#the-look); empty until saved), `updated_at` |
| `post_mail_settings` | the weekly mail of the weekend post, at most one row (`id` is 1): `enabled`, `weekday` (1 is Monday, 7 is Sunday), `subject_template`, `updated_at`. Until saved: off and Sunday; `subject_template` is empty until a subject is saved, which means the default of [the language](#the-language-of-the-weekend-post) |
| `post_mail_recipient` | `id`, `address` (unique ignoring case), `created_at`; at most 50. Plain addresses, not skali users: deleting an account does not touch the list |
| `post_mail_held` | those told when the weekly mail is held: `id`, `address` (unique ignoring case), `created_at`; at most 50, with the rules of `post_mail_recipient` |
| `post_sending` | one sending of a weekend's post: `id`, `saturday`, `scheduled` (true for the weekly mail, of which there is one per weekend; no new row is false: such rows are of sends to one address by an earlier version), `result` (see [the weekly mail](#the-weekly-mail); empty while under way or when interrupted), `reason`, `reached` and `unreached` (ids of `post_mail_recipient`: who got the post, and who the last attempt could not send to), `sent_by` (the id of the user who sent it to everyone by hand; empty for the weekly mail), `held_game`, `held_game_at` and `held_side` (of a held weekend whose name is too wide: the game's teams, when it starts in local time, which the page names it by in the language in force, and the side; `reason` then holds the picture's [`picture_refused`](#post-picture)), `held_told` (whether the telling mail went out), `at` |
| `request` | `id`, `state` (`draft`, `requested`, `in_progress`, `accepted` or `declined`), `requester` (the user's id), `event_id`, a copy of the game as it was asked for (`uid`, `origin`, `team`, `title`, `home`, `away`, `series`, `starts_at`, `ends_at`, `gathers_at`, `all_day`, `venue`), `agreed_at` (of an accepted one), `comment`, `answer` (the handler's comment), `offer_day`, `offer_earliest`, `offer_latest` (the handler's new suggestion), `coaches_sent` (the handler's last answer is [sent to the coaches](#send-to-coaches)), `to_review` (marked by a sync, see [To review](#to-review-and-removed-games)), `review_sent` (that is sent to the coaches), `closed_at` (of a [closed](#closed-requests) one), `created_at` |
| `request_told` | who has got the handler's last answer to a request: `request_id`, `user_id` |
| `request_suggestion` | the suggestions of a request: `request_id`, `position`, `day`, `earliest`, `latest` |
| `game_changes` | at most one row (`id` is 1): `responsible` (the id of the user the requests are mailed to, or empty) and `margin` (the minutes of [tight](#clashes): a whole number from 0 to 120, both included, where 0 means that no game is Tight by its times; 30 until set. One stored above 120, from when the range was 0 to 240, is read and used as 120) |
| `team_pair` | the pairs chosen by hand: `team` (a team of the calendar) and `team_id` (its id in `teams`, with no key to it) |
| `set_aside` | the pairs that are [set aside](#setting-a-clash-aside): `one_id` and `other_id` (the two games' events, the lower id first; deleted with either), `set_by` (the user's id only, ADR 0016), `set_at` |
| `team_colour` | each team's colour: `team` (a team of the calendar) and `colour` (1 to 16) |
| `run` | `id`, `source_id` (deleted with the source), `trigger` (`manual` for the button, `cli` for the command, or `schedule` for the tick), `actor_user_id` (the user's id only, ADR 0016; empty for the tick), `started_at`, `finished_at`, `result` (`ok`, `failed` or `stopped`), `added`, `updated`, `cancelled`, `deleted`, `error`, `why` (`jsonb`: the same reason as a code with what the sentence names), `skipped` (`jsonb`: the events of the feed that could not be read, each with `title`, `date` and `reason`) |

`manual` events are written only as in [Manual events](#manual-events), and no sync touches them.

Adding, changing and deleting a source put `calendar.source.created`, `calendar.source.updated` and
`calendar.source.deleted` in skali's audit log, and a sync that a user starts puts
`calendar.source.synced` there, whatever its result. Each has the source's id as target and its
kind as detail; a sync that skipped events also has their number, `skipped`, and no title. A dry run, a sync that is refused before it becomes a run and a sync by
the tick leave no entry.

Saving the weekend post's settings puts `calendar.weekend_post.settings_updated` in the audit log,
with the number of stored home venues (`home_venues`) as its only detail. Saving its look puts
`calendar.weekend_post.look_updated` there, and each sample stored after that or after an upload
`calendar.weekend_post.sample_saved`, both with no details. Uploading a background puts
`calendar.weekend_post.background_set` there, with its `content_type` and `size` as details.

Saving the settings of the weekly mail puts `calendar.weekend_post.mail_settings_updated` in the
audit log, with `enabled` and `weekday` as details. Sending to everyone puts
`calendar.weekend_post.sent_to_everyone` there, with `by` (the sender's user id), `names_changed`
(how many shorter names the mail had, never which) and the numbers `recipients`, `sent` and `failed`
and whether it was sent `again`. Adding and removing a recipient put
`calendar.weekend_post.recipient_added` and `recipient_removed` there, and for the held list
`held_recipient_added` and `held_recipient_removed`, each with the number of the row as target and
never an address.
A send to yourself from the tile or the command puts
`calendar.weekend_post.sent_to_me` there, with no details.
`calendar.weekend_post.recipient_added` and `calendar.weekend_post.recipient_removed` there, with
the recipient's id as target and no details, so no address.

## Manual events

Whoever holds `calendar.edit` adds, edits and deletes events by hand, on the pages of the calendar
or with `skali calendar event`; the route and the command of each action call the same function.
Anyone with the permission may change any manual event. Imported events are read-only, but for
the answer to [may be a game](#may-be-a-game). An event
added by hand is `scheduled` and never all day.

An event opened in a calendar is edited where its details are shown, beside the calendar or as a
sheet. With something typed in that form, a tap outside it or Close asks before discarding it; its
own Cancel and Escape discard at once.

| Field | Holds |
|---|---|
| `kind` | `match`, `cup`, `practice` or `event` |
| `title` | required, except for a match or a cup with both `home` and `away`: without one it is called "Home – Away" wherever a title is shown or given, and follows the teams when they change |
| `starts_at`, `ends_at` | required, local times of the club's timezone such as `2027-08-16T18:00` (a space may stand for the `T`); the end is not before the start |
| `team` | a known name or a new one; empty for a club event |
| `venue`, `description` | free text |
| `home`, `away`, `series`, `gathers_at` | of a match or a cup only, and dropped of another kind; `gathers_at` is the start when left out |

Each action puts `calendar.event.created`, `calendar.event.updated` or `calendar.event.deleted`
in skali's audit log, with the event's id as target and no details, so no name or email.

## Sources

A source has a name, a kind with its settings, and whether it syncs daily. `svenskalag` is the only
kind.

| Setting | Means |
|---|---|
| `url` | the calendar address. `webcal://` is stored as `https://`; any other scheme is refused |
| `team_suffix` | what the source adds to a team's name, such as the club's |
| `cup_words` | plain words that mark an event as a cup, to be found in its title ignoring case; a comma parts two words |
| `practice_words` | the same for a practice; `träning` unless set |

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
| home, away, series | a title `Match: A - B (series)`; of an event that [may be a game](#may-be-a-game), its two sides |
| status | `cancelled` for `STATUS:CANCELLED`, else `scheduled` |
| start, end | times ending in `Z` are UTC, all others are in [the club's timezone](#the-clubs-timezone), whatever zone they name. `VALUE=DATE` is all day. A missing end, or one before the start, is an hour after the start, or a day for an all-day event |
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

### May be a game

When it is unclear what an event is, skali does not guess. An event is tagged **may be a game**
when its title, without the team after `//`, has the form `A - B` (two sides that are not empty,
parted at the first ` - `) and the rules above read it as `event`, not as `match`, `cup` or
`practice`. It is stored as `event` with `A` as `home` and `B` as `away`, which are not shown as
teams while the tag is there, and it is not among the games or in the weekend post. Events added in
skali are never tagged.

Who has `calendar.edit` sees the tag in the club calendar and the team calendar, and answers it in
the event's details:

- **Mark as game**: it becomes a `cup` with no series, `A` at home against `B`. It is then in the
  game schedule, and at a home venue in the weekend post.
- **Not a game**: the tag and the two sides go, and it stays an `event`.

A sync keeps the mark, kind and sides, for as long as the title is the same; an event with a
changed title is read anew.

A marked event's details have **Take back the mark**, for who has `calendar.edit`; an event that was
never marked has no such button. It clears the mark as if the event had never been marked: it is an
`event` again, tagged may be a game, with the two sides of its title, and so out of the game schedule
and the weekend post. It can be marked again, and the next sync keeps it tagged and unmarked.

Events stored before there was a tag are tagged by the next sync that reads them from the feed, and
keep their ids; events from before the sync window are not read again, and stay as they are.

## Fetching

A sync without a saved file fetches the source's address:

- over `https` only, also after a redirect, with at most 5 redirects and no `Referer`;
- within 30 seconds for the connection, and 60 seconds for the whole fetch, the answer's body included;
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

A sync that reads its feed names the events it skipped, also when it is stopped: the command prints
them under "Skipped", as a dry run does, and the run keeps them. The run log says how many they are
and shows the date, title and reason of the first twenty. Server log lines and the audit log have
only the number.

One sync of a source runs at a time: a second one is refused and leaves no run. A sync started on
the page runs to its end also when the page is closed.

## Scheduled syncs

`skali tick` (`just tick <variant>`) syncs every source with `sync_daily` on, once at each tick, as
the system, with the trigger `schedule` and never confirmed, once [`teams` has a team](#teams). A deployment runs it once a day (see
[Running the tick](../../README.md#running-the-tick)), so a `failed` or `stopped` sync is tried
again the next day. A source with `sync_daily` off is synced only by hand.

The exit code is zero also when a sync failed or stopped, which the run log records, and when a
source was passed over because its sync was running. It is non-zero when the database refuses a
source's sync or the sources cannot be read, after the other sources have had their turn.

## API

Under `/api/modules/calendar`. Refusals are 400, 401, 403, 404 or 409 with `{"reason": "..."}`.

A source is written as `{"name", "sync_daily", "kind": "svenskalag", "url", "team_suffix",
"cup_words", "practice_words"}`. Left out, `sync_daily` is true, the practice words are
`träning` and the rest is empty.

| Route | Permission | Answers |
|---|---|---|
| `GET /admin/game-changes` | `calendar.configure` | `200 {"responsible", "margin", "margin_range", "users", "unavailable"}`: the responsible user's id or null, the tight margin in minutes, the margins that are taken, `{"lowest", "highest"}`, and who can be picked, each `{"id", "name"}`: the holders of `games-handle` who are invited or active. `unavailable` is null, or, when the stored responsible user is not among them, `{"name", "why"}`, with `why` `disabled`, `no_address` or `no_tile` |
| `PUT /admin/game-changes` with `{"responsible", "margin"}` | `calendar.configure` | `204`, and `calendar.game_changes.settings_updated` in the audit log, with both as details; `400 {"reason": "responsible_invalid"}` (not one who can be picked; the stored responsible user is kept though they cannot), `"margin_invalid"` (not 0 to 120) or `"settings_invalid"` |
| `GET /admin/teams` | `calendar.configure` | `200 {"teams": [...], "roster": [...]}`: the calendar's teams by name, each with `name`, `team_id` (the paired team, or null), `by_hand`, `name_match` (the team its name alone pairs it with, or null) and `coaches` (names) and `colour` (1 to 16); and the teams of `teams`, each with `id`, `name` and `group` |
| `PUT /admin/teams/pair` with `{"team", "team_id", "unpaired"}` | `calendar.configure` | pairs the calendar's team by hand, or by its name again when `team_id` is null; with `"unpaired": true` and a null `team_id` it is "No team", unpaired whatever its name (`by_hand` true, `team_id` null): `204`; `404 {"reason": "calendar_team_unknown"}`; `400 {"reason": "team_unknown"}` or `"pair_invalid"` |
| `PUT /admin/teams/colour` with `{"team", "colour"}` | `calendar.configure` | gives the calendar's team that colour, 1 to 16: `204`, and `calendar.team.coloured` in the audit log; `404 {"reason": "calendar_team_unknown"}`; `400 {"reason": "colour_invalid"}` |
| `GET /admin/sources` | `calendar.configure` | `200 {"sources": [...]}`, by name: each as above with `id` and `events`, the number of its stored events |
| `POST /admin/sources` | `calendar.configure` | `201` with the source; `400 {"reason": "name_empty"}`, `"url_not_https"` or `"source_invalid"` (not of this shape); `409 {"reason": "name_taken"}` |
| `PUT /admin/sources/{id}` | `calendar.configure` | replaces the source: `200` with it; refused as above, and `404 {"reason": "source_unknown"}` |
| `DELETE /admin/sources/{id}` | `calendar.configure` | `204`; `404 {"reason": "source_unknown"}`; `409 {"reason": "sync_running"}` |
| `GET /sync/sources` | `calendar.sync` | `200 {"sources": [{"id", "name", "sync_daily"}], "is_admin"}` |
| `GET /sync/sources/{id}` | `calendar.runs.read` | `200 {"id", "name", "sync_daily", "source", "runs"}`, `source` being `{"kind", "team_suffix", "cup_words", "practice_words"}`, without the address, and `runs` the last ten, the latest first; `404 {"reason": "source_unknown"}` |
| `POST /sync/sources/{id}` with `{"confirm": false}` | `calendar.sync` | fetches and syncs the source: `200` with the run, whether its `result` is `ok`, `failed` or `stopped`; `409 {"reason": "sync_running"}`, or `"teams_first"` while `teams` has no team; `404 {"reason": "source_unknown"}`. `confirm` lets it delete more than half. The counts of a `stopped` run are of what it did not do |

A run is `{"id", "trigger", "started_at", "finished_at", "result", "added", "updated",
"cancelled", "deleted", "error", "why", "skipped", "skipped_count"}`, its times in the club's timezone.
`error` says in English why the run changed nothing, and `why` the same as `{"code", ...}`:
`connect_timed_out`, `timed_out`, `redirected`, `address_not_https`, `unreachable`, `not_fetched`,
`file_not_read` (the file the command was given), `server_answered` (with `status`), `too_large` (`megabytes`), `not_a_calendar`, `not_utf8`,
`not_written` or `would_delete` (`deleted`, `stored`, `from`). Both are `null` for a run that was
synced.
`skipped` is the first twenty of the events that could not be read, each `{"title", "date",
"reason"}`, `date` being `null` when the event has no readable start and `reason` `no_start`,
`no_uid`, `same_uid` or `recurrence_not_understood`; `skipped_count` is how many there are.

### Reading events

| Route | Permission | Answers |
|---|---|---|
| `GET /events` | `calendar.read` | `200 {"events": [...], "more"}`, the earliest first |
| `GET /seasons` | `calendar.read` | `200 {"seasons": [{"name", "starts_on", "ends_on", "teams"}]}`: every half year that has an event, the newest first, with the team names in it, sorted. An event that lasts into a second half year counts in both |
| `GET /teams` | `calendar.read` | `200 {"teams": [...], "colours": {...}}`: the distinct team names on stored events, sorted, and each one's [colour](#team-colours) by its name |
| `GET /may-edit` | `calendar.read` | `200 {"may_edit"}`: whether the caller has `calendar.edit`, which the page asks before it shows the controls |
| `GET /timezone` | `calendar.read` | `200 {"timezone"}`: the zone the calendar tells times in (skali's), by which a page knows what day it is |

An event is `{"id", "origin", "kind", "status", "team", "home", "away", "series", "title",
"starts_at", "ends_at", "all_day", "gathers_at", "venue"}`, its times in the club's timezone, and
`"maybe_game": true` while it is tagged [may be a game](#may-be-a-game), and
`"marked": true` while it is marked as a game or not a game. The
description is not given: it is free text of many people, and is read one event at a time.

| Route | Permission | Answers |
|---|---|---|
| `GET /events/{id}/description` | `calendar.read` | `200 {"description"}`, to a logged-in user; empty for a visitor, also where the tile is granted to the public. An unknown id is `404 {"reason": "event_unknown"}` |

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

### Writing events

| Route | Permission | Answers |
|---|---|---|
| `POST /events` with the fields of [a manual event](#manual-events) | `calendar.edit` | `201` with the event as [`GET /events`](#reading-events) gives it, its `description` and `own_title`, the title as written: empty for a game called by its teams |
| `GET /events/{id}` | `calendar.edit` | `200` with the same, of a manual event; the form reads it for the description |
| `PUT /events/{id}` with all the fields | `calendar.edit` | replaces the event: `200` with it |
| `DELETE /events/{id}` | `calendar.edit` | `204` |
| `PUT /events/{id}/game` with `{"game": true}` | `calendar.edit` | marks an event that [may be a game](#may-be-a-game): `200` with it as [`GET /events`](#reading-events) gives it, and `calendar.event.marked` in the audit log, with `game` as detail. `404 {"reason": "event_unknown"}`; `409 {"reason": "not_tagged"}` for one that is not tagged, such as one marked already; `400 {"reason": "mark_invalid"}` |
| `POST /events/{id}/unmark` with `{}` | `calendar.edit` | takes the mark back: `200` with the event, tagged again, and `calendar.event.unmarked` in the audit log, without details. `404 {"reason": "event_unknown"}`; `409 {"reason": "not_marked"}` for one that is not marked |

They refuse with `400 {"reason": "title_empty"}`, `"time_invalid"`, `"end_before_start"` or
`"event_invalid"` (not of this shape), `404 {"reason": "event_unknown"}` and, for an
imported event, which is not read here either, `409 {"reason": "event_imported"}`.

### Reading a team's events

The team calendar's routes are its own, so that its grant opens nothing else.

| Route | Permission | Answers |
|---|---|---|
| `GET /team/events` | `calendar.team.read` | as [`GET /events`](#reading-events), for the teams asked for with `team`, one or several, and always the club events: `club` is not heard. Without a `team` it is `400 {"reason": "team_missing"}` |
| `GET /team/events/{id}/description` | `calendar.team.read` | as `GET /events/{id}/description` |
| `GET /team/seasons` | `calendar.team.read` | as `GET /seasons` |
| `GET /team/teams` | `calendar.team.read` | as `GET /teams` |
| `GET /team/may-edit` | `calendar.team.read` | as `GET /may-edit` |
| `GET /team/timezone` | `calendar.team.read` | as `GET /timezone` |

A grant of `team-calendar` lets its holder name any team, so it shows every event of every team and
every club event; what it does not open is the routes of the other tiles.

### Reading games

The game schedule's routes are its own, so that its grant opens nothing else.

| Route | Permission | Answers |
|---|---|---|
| `GET /games` | `calendar.games.read` | `200 {"games": [...], "more"}`: the events of kind `match` and `cup`, as [`GET /events`](#reading-events) gives them. It takes the same parameters and refuses the same; `kind` only narrows the two, so that another kind lists nothing. It also takes `coach`, any number of times, a name of `GET /games/coaches`: those coaches' games are listed with those of `team`, without games of no team (a visitor's `coach` is passed over); and `clashes=true`, `other_halls=true` and `no_coach=true`, the three boxes (`clashes_invalid`, `other_halls_invalid` and `no_coach_invalid` for another value than `true` or `false`). `no_coach` is passed over with fewer than two coaches. `requests=true` is the box [Requests](#handling-requests) (`requests_invalid` for another value) |
| `POST /games` | `calendar.games.read` | as `GET /games`, with the same parameters, and a body `{"links": [{"coach", "team"}]}`: a visitor's [own links](#own-links), which count where a box is ticked. `400 {"reason": "link_invalid"}` when the body cannot be read; a logged-in user's is passed over |
| `GET /games/clashes` | `calendar.games.read` | `200 {"games", "coaches", "count"}`: the coming games that [clash](#clashes), the earliest first, each as `GET /games` gives it with `clash`, its mark (`clash`, `tight`, `same-cup` or `not-final`), and `clashes`, a list of `{"with", "mark", "coaches"}`: the other game's `id` and the shared coaches' names. `coaches` holds each team's coaches under the calendar's name of it. To a visitor both `coaches` are empty. It takes the parameters of `GET /games` but the boxes: with a `coach`, only the clashes of the checked coaches are told (see [the picks](#picks-on-the-game-schedule)), and `count` is `{"games", "clashing"}`: the coming games that the parameters list, not cancelled, and how many of them clash. With two or more coaches it also has `group`, see [Group mode](#group-mode): `{"games": [...]}`, the listed games that need a coach, each as `GET /games` gives it with `free` (names), `busy` (`{"coach", "game", "hall"}`: their game in the way, and whether it is the hall and not the time), `taken` (`{"coach", "game", "why"}`: who is free but not given a game without `suggested`, with the game they are given that is in the way, and why: `time`, `hall_limit`, `tight` or `team_halls`), `suggested` (a name, or null) and `no_coach`. Also `set_aside`: the pairs that would clash were they not [set aside](#setting-a-clash-aside), the earliest first, each `{"games": [game, game], "mark", "at"}`, with `by`, the name of who set it aside, for a logged-in caller, and `may_undo` where the caller may. A clash that the caller may set aside has `may_set_aside` |
| `POST /games/clashes` | `calendar.games.read` | as `GET /games/clashes`, with the same parameters and the body of `POST /games` |
| `PUT /games/set-aside/{one}/{other}` | `calendar.games.read` | [sets aside](#setting-a-clash-aside) the clash of the two games, by their ids: `204`, also when it is already. `403 {"reason": "forbidden"}` for who coaches neither team, a visitor included; `409 {"reason": "not_clashing"}` for two games that are not a Clash or a Tight |
| `DELETE /games/set-aside/{one}/{other}` | `calendar.games.read` | undoes it: `204`. `403 {"reason": "forbidden"}` for another than who set it aside or an admin; `409 {"reason": "not_set_aside"}` |
| `GET /games/coaches` | `calendar.games.read` | `200 {"coaches": [{"name", "teams"}]}`: who can be picked, by name, each with the calendar's names of their teams that have a match or a cup, with those of the caller's [own links](#own-links). Empty to a visitor |
| `GET /games/events/{id}/description` | `calendar.games.read` | as `GET /events/{id}/description`, of a match or a cup only; another event is `404` |
| `GET /games/seasons` | `calendar.games.read` | as `GET /seasons`, counting matches and cups only |
| `GET /games/teams` | `calendar.games.read` | as `GET /teams`, the teams with a match or a cup |
| `GET /games/may-edit` | `calendar.games.read` | as `GET /may-edit` |
| `GET /games/timezone` | `calendar.games.read` | as `GET /timezone` |

### Clashes

The clashes are of the coming matches and cups that are not cancelled. They are part of
`calendar.games.read`, so a visitor who is given the game schedule sees them. A game's coaches are
those of the team of `teams` that its team is [paired](#teams) with; an unpaired team has none.
Coaches linked to one user are one person, whatever their names; a coach linked to no user has no
clashes, also where another coach has the same name.

A coach is busy from the gathering to the end of a game, and of an all-day one from its start to its
end. Between two games that share a coach:

- **Clash**: the busy times overlap, and it is not Same cup.
- **Same cup**: two cups whose busy times overlap and whose venues are in the same town: the part
  after the last comma of the venue, or the whole venue where there is none. The mildest of the
  three, Clash, Tight and Same cup. A cup and a match are never Same cup.
- **Tight**: they do not overlap, the halls differ, and less than the tight margin is between one's
  end and the other's gathering. The margin is 30 minutes until an admin sets another on the Game
  changes tab: a whole number of minutes from 0 to 120, both included. With 0 no game is Tight by
  its times.

A cup counts as a match does, in Tight and in the rules of a day. Two games of one team whose busy
times overlap are marked as two teams' games are, Clash or Same cup, in one hall too. Those that do
not overlap are never a clash by their times: in two halls, the first rule of the day covers them.
Two rules go by the day:

- **One team in two halls** on a day is a Clash.
- **Three halls in a day**: where one coach's games of a day are in three halls or more, each change
  of hall between two teams' games is a Clash, also where the two are Tight.

Halls and towns are compared ignoring case and spaces. A match or a cup without a venue likely has no
final time either, so where a rule marks it, the mark is **Not final**, also between two cups: an
overlap, Tight where the halls cannot be told, one team on a day, and three halls in a day where a
game without a venue may be the third hall (then every change of hall of that day is Not final). A
game takes its worst mark: Clash, then Tight, then Same cup, then Not final. A played game has no
mark and takes no part.

### Setting a clash aside

A coach can set a **Clash** or a **Tight** aside, in a game's details: "this is fine, I can deal
with it". Same cup and Not final cannot be set aside.

- **Who**: a coach of one of the two games' teams, as [paired](#teams) with `teams`. Own links make
  no coach, and an admin who coaches neither team cannot.
- **What it does**: the pair counts for nobody, anywhere: not in the marks, the clash totals, the
  **Clashes** box or "Next clashes", and not in [group mode](#group-mode), the mail of a request or
  `list_game_clashes`. A game with other clashes takes the worst of those that still count. "Same
  day in different halls" is no clash, and still lists the games.
- **In the [check of a new time](#asking-for-a-new-time)** the pair is left out only where the
  checked time is the game's own. At another time it is checked as any other pair, since a new
  time lapses the set-aside.
- **Where it is read**: the game's details, folded under "Set aside (n)", with who set it aside and
  the day. Everyone who sees the game schedule reads it; a visitor is not told who.
- **Undo**: by who set it aside, or by an admin, who is a holder of `calendar.configure`.
- **It lapses** as soon as either game gets a new time (start, end, gathering or all day) or venue,
  through a sync, an edit by hand or an accepted request: the mark is back if the pair still
  clashes. Changing the time back does not set it aside again. It also goes with a deleted game.

A deleted account leaves what it set aside, named as "a deleted account"; only an admin can then
undo it. The audit log has `calendar.clash.set_aside` and `calendar.clash.set_aside_undone`, with
the ids of the two games.

### Group mode

With two or more coaches picked, the game schedule says who of them can take which game. Like the
clashes, it goes by the coming matches and cups that are not cancelled, but only by those with a
venue: a game without one is not final, so it is given no coach, never counts as without one and
keeps no coach from another game. It goes by the teams of each picked coach.

- **Shared teams** are the picked teams; with none picked, those that more than one picked coach
  has; where there is none either, all their teams. Each game of a shared team needs one coach, and
  any picked coach may be given it, also a coach of another team. Each coach's games of their other
  teams are **fixed**: the coach is there anyway.
- A day is **crowded** when its shared and fixed games are more than two, in more than two halls.
  On it a coach is in one hall only, else in two at most.
- A coach is **busy** for a shared game when a fixed game of theirs clashes with it by time (Clash,
  Tight or Same cup), or when being at it too would take them to more halls that day than allowed.
  Otherwise they are **free**.
- Shared games that clash with each other, or are on one day in different halls, are searched
  together. The search gives as many of them as it can a free coach: no two that clash, no one team
  in two halls on a day, and no more halls than allowed. Among equal answers, the coach picked first
  and the earlier game win. Up to 14 such games every way is tried; with more, each game in turn
  gets the first coach who can.
- The search has a budget of a million steps for one answer, over all its games. When it runs out,
  the games then searched take the better of what was found and the first coach who can, and those
  after them get the first coach who can. The answer may then leave more games without a coach than
  it has to. The budget is a safety net: the search drops a way as soon as the free coaches left are
  too few to beat the best found, also for many games at the same moment.
- A game without a suggested coach tells of each free coach what keeps them from it, beside the
  games that they are given: the busy times overlap; else a crowded day allows one hall; else there
  is too little time between the two halls; else it is the same team in another hall that day.
- A game left over has **No coach**. A team that a picked coach has only as an own link is never
  without a coach: nobody can tell whether it has one. A visitor picks no coach, so has no group.

Halls are compared as for the clashes. Two games that overlap need two coaches, also two of one team
in one hall, and also where they are marked Same cup.

### Asking for a new time

A coach of a game's teams, a holder of `games-handle` or an admin opens a match of the Game schedule and picks **Ask for a new
time**: one to three suggestions, the best first, each a date with an optional window, and one
optional comment of at most 1000 characters. It can be asked of a coming match of a team that is not
cancelled; cups cannot be moved, but count in the check. Only the coaches that `teams` has count: an own link makes no one a
coach; a holder of `games-handle` may ask for any game, an unpaired team's too. A game with a
request that is requested or in progress takes no other (`409 {"reason": "request_open"}`). Saving keeps a **draft**, listed under **To ask for a new time**, one to each game and
requester; saved again it takes the place of the one before. Nothing is sent. **Remove draft**, in
the form of a game with a draft, removes it after a question; Cancel keeps it. Deleting an account deletes its requests, and leaves no responsible user where it was that one.

| Route | Permission | Answers |
|---|---|---|
| `GET /games/requests` | `calendar.games.reschedule` | `200 {"teams", "any", "drafts"}`: the calendar's names of the teams the caller coaches, whether they may ask for any game, and their drafts, each `{"id", "game", "suggestions", "comment"}` |
| `POST /games/requests/check` with `{"game", "suggestions"}` | `calendar.games.reschedule` | `200 {"verdicts"}`, one for each suggestion in their order: `{"colour", "games", "too_short"}` |
| `PUT /games/requests/drafts/{game}` with `{"suggestions", "comment"}` | `calendar.games.reschedule` | `204`: the draft is kept |
| `DELETE /games/requests/{id}` | `calendar.games.reschedule` | `204`: the caller's own draft with that id is removed; `404 {"reason": "draft_unknown"}` for another user's, a sent request or an unknown id |

A suggestion is `{"date", "from", "to"}`, the times as `18:30` and both optional. The two writing
routes refuse with `403` who is no coach of the game's teams, `404 {"reason": "game_unknown"}`, and
`400` with `game_not_askable`, `suggestions_invalid` (none, more than three, or unreadable),
`window_invalid` (`to` without `from`, or not after it), `date_past` or `comment_too_long`.

**The check** places the game at the suggested time, with its venue, length and gathering, and reads
the [clash rules](#clashes) for the coaches of its teams, with the requester's own links:

- With `from` and `to`, the game may lie anywhere between them, gathering included. With `from`
  alone, the gathering is then. Without a time, the whole day.
- **green**: there is room without a mark. **orange**: the only room is Tight or Not final.
  **red**: every place in the window is a Clash, and `games` names those that fill it; `too_short`
  where the window does not hold the game at all.
- Sent requests (requested, in progress, accepted) count. A suggestion with a window is busy for the
  whole window, one without a time counts for the day rules only, and of an accepted request only
  the agreed time counts, of the last asked where a game has two. After the handler's new
  suggestion only that one counts. Declined and taken back requests and drafts do not count.

The two entries of an internal game (the same two sides at the same time and place) move together.

### Send request

**Send request**, under the drafts, sends all of the requester's drafts at once
(`POST /games/requests/send`, `calendar.games.reschedule`). Each is checked again, against every
game, every sent request and the other drafts. A draft stops the sending when a suggestion of it is
**red**, when its game is played, cancelled or gone, when a suggested day has passed, when the
requester no longer coaches the game, or when the game has an open request. All such drafts are listed, each with **Remove this draft**,
and nothing is sent. An **orange** suggestion is sent, with its warning in the mail.

Otherwise one mail goes to the **responsible user**, picked on the Game changes tab among the invited
and active holders of `games-handle`, with the requester's address as Reply-To (ADR 0037 §6). It says
who asks and, per game, the team and the sides, the present time and venue, the game's clashes today,
the suggestions with their windows and warnings, and the comment, and links to
`/calendar/games?requests=true`. It is in the language in force. The drafts then are **requested**.
The audit log has `calendar.request.sent` with the request ids and their number only.

It answers `200 {"requests", "to"}`, the number sent and the responsible user's name, or
`200 {"blocked": [{"id", "game", "why", "verdicts"}]}`, `why` being `clash`, `game_gone`,
`date_past`, `not_yours` or `request_open`. Nothing changes, and the drafts stay drafts, with
`400 {"reason": "nothing_to_send"}`, `409 {"reason": "no_responsible"}`,
`409 {"reason": "responsible_unavailable"}` (no longer invited or active, or no longer a holder) and
`502 {"reason": "mail_failed"}`.

### Handling requests

A holder of `games-handle`, and an admin, sees every sent request and may answer it. A coach who is
neither sees their own requests
and those for the games of the teams they coach, with suggestions and comments. Everyone else,
visitors included, sees only that a game is accepted: no name, suggestion or comment leaves the
server for them.

On the Game schedule each game's newest request is marked on it, and its details show the requests.
The box **Requests**, for the handler and for coaches, lists the games with a request that the
reader follows. An **accepted** game stays at its old time with "Moves to <day time>", and an
outline at the new time opens it. A game added by hand is moved at once. The link in the mails,
`/calendar/games?requests=true`, opens the list with Requests ticked.

The handler answers a request, each time with a comment or none, which takes the place of the one
before:

- **Set in progress**, while it is requested or in progress.
- **Accept** an exact day and start, also outside the suggestions. The form says what the
  [clash rules](#clashes) say of it, as a warning only. An accepted request can be accepted again
  with another time.
- **Decline**. With a new suggestion the request is in progress again, and the handler accepts it or
  another time later; without one it stays declined and a coach may ask again. Declining an accepted
  request moves a game added by hand back to where it was asked from.

The requester can **take back** their own request while it is requested or in progress, after a
question. It is deleted, and the responsible user gets one mail about it. It is taken back also
where no mail can be sent, and the page then says so.

#### To review and removed games

A [sync](#sync) marks each open request (requested, in progress, accepted or declined) whose game
it moves (the same `uid`, a new start) or removes (the `uid` is no longer in the feed) **To
review**. It closes nothing, and marks nothing for a game without a request. A change of hall alone,
and an edit or a deletion by hand, mark nothing.

The handler has two boxes on the Game schedule, which are not saved. While one is ticked, its
requests are listed in place of the games, whatever the other filters say:

- **To review**: each marked request, saying the new time and whether it is the agreed one, or that
  the game is removed.
- **Removed games**: each request whose game the calendar no longer has, struck through, as the
  request kept the game.

A request whose game is removed counts in no check of another request, also while it is open.

A request to review has a tick, **Keep open**, which takes the mark off until the game moves again,
and **Close**. **Close all ticked** closes the ticked ones. A removed game that is kept open has
**Close** only.
Both **Close** and **Close all ticked** ask first, as **Close request** in the game's details does,
and Cancel closes nothing.

#### Closed requests

A closed request is shown to nobody, counts in no check and is not in the way of a new one. The
handler closes one from the lists above, or with **Close request** in the game's details, after a
question. The [tick](#scheduled-syncs) closes a request the day after its game has been played, in
the club's timezone: by the agreed time where that is later, and of a removed game by the time the
request has. It deletes requests closed more than 12 months ago.

| Route | Permission | Answers |
|---|---|---|
| `GET /games/requests/sent` | `calendar.games.read` | `200 {"requests", "handles"}`: each `{"id", "game", "games", "state", "agreed_at", "removed", "to_send", "review", "details"}`, `removed` being `true`, and only there, when the calendar no longer has the game (such a request is given only to who follows it), `to_send` being `true`, and only there, for the handler of a request that is [to send to the coaches](#send-to-coaches), `review` being `"moved"` or `"gone"`, and only there, for the handler of a request [to review](#to-review-and-removed-games), `games` being the ids of the game's entries; `details`, with `{"mine", "requester", "suggestions", "comment", "answer", "offer"}`, only for who follows it. `handles` is whether the caller answers requests |
| `POST /games/requests/{id}/state` with `{"state", "comment"}` | `calendar.games.handle` | `204`. `state` is `in_progress`, `accepted` with `starts_at` as `2027-08-16T18:00`, or `declined` with an optional `suggestion`. `404 {"reason": "request_unknown"}`, `409 {"reason": "request_closed"}`, `400` with `time_invalid`, `date_past`, `window_invalid`, `comment_too_long` or `suggestions_invalid` |
| `POST /games/requests/{id}/check` with `{"starts_at"}` | `calendar.games.handle` | `200 {"verdict"}`, as of a suggestion |
| `POST /games/requests/send-to-coaches` with `{"requests"}`, their ids | `calendar.games.handle` | `200 {"mailed", "without_mail"}`: how many got mail, and who got none, each `{"name", "why"}` with `why` `no_user`, `no_address` or `failed`. `409 {"reason": "request_unchanged"}` when a request is not one to send, and `502 {"reason": "mail_failed"}` when no mail could be sent at all |
| `POST /games/requests/close` with `{"requests"}`, their ids | `calendar.games.handle` | `204`; `404 {"reason": "request_unknown"}` when none of them is an open request |
| `POST /games/requests/{id}/keep-open` with `{}` | `calendar.games.handle` | `204`; `404 {"reason": "request_unknown"}` when it is not to review |
| `POST /games/requests/{id}/take-back` with `{}` | `calendar.games.reschedule` | `200 {"mailed"}`; `404 {"reason": "request_unknown"}` for another user's, `409 {"reason": "request_closed"}` for an accepted or declined one |

#### Send to coaches

Under the drafts on the Game schedule, the handler gets **Send to coaches**: a tick for each request
that is In progress, Accepted or Declined and answered since it was last sent, and for each
[to review](#to-review-and-removed-games) that is not sent since its game moved or was removed,
also a Requested one. The mail then says so. Another change to the game in the calendar does not
make it one to send. Once its game is played, a request is no longer
one to send, also when it was never sent. Each person gets one mail with all their ticked
games, grouped by state, each with the handler's comment and any new suggestion: the coaches of the
teams of the games (own links do not count) who have a user with an address, and the requester. The
mail's Reply-To is the handler's address, and it is in the language in force.

The page says how many got mail and lists who got none, and why: a coach with no user, a user with no
address, or a mail that failed. A request whose every mail went out is no longer one to send, until
the handler answers it again. One with a failed mail stays, and sending it again mails only those who
have not got it. A coach without a user or an address does not keep it.

The audit log has `calendar.request.sent_to_coaches`, with the request ids, the ids of the users
mailed, their number and the number who got none.

The audit log has `calendar.request.state_set`, with the request's id and state,
`calendar.request.closed`, with the ids, `calendar.request.kept_open`, with the id, and
`calendar.request.taken_back`, with its id. What the tick closes is not logged. No comment is logged.

### Saved filters

| Route | Permission | Answers |
|---|---|---|
| `GET /filter`, `GET /team/filter`, `GET /games/filter` | the read action of the tile | `200 {"filter"}`: the caller's saved filter of that tile, or `null` |
| `PUT` of the same paths, with a filter or `null` | the read action of the tile | `204`: the filter takes the place of the saved one, and `null` clears it; `400 {"reason": "filter_invalid"}` |

They answer only a logged-in caller: a visitor is `401`, also on a tile granted to the public.
Deleting an account removes the user's saved filters
([ADR 0037](../../docs/adr/0037-registered-users.md) §5).

### The weekend post's routes

| Route | Permission | Answers |
|---|---|---|
| `GET /weekend-post/weekend` | `calendar.post` | `200 {"saturday", "sunday", "may_send"}`, the days of next weekend and whether the caller has `calendar.post.send`; the days are from Monday to Friday the coming one, on Saturday and Sunday the current one, by [the club's timezone](#the-clubs-timezone) |
| `GET /weekend-post` | `calendar.post` | `200 {"saturday", "sunday", "days", "left_out", "venues_set"}`, see [Rows of the post](#rows-of-the-post) |
| `POST /weekend-post/render` with `{"rows": ["123", "130+131"]}` and, if wanted, `names` | `calendar.post` | `200 {"text", "png_base64", "picture_refused", "picture_refused_game", "picture_refused_side", "picture_refused_row"}`: the post text of those rows of next weekend, see [Post text](#post-text), and the picture of them, see [Post picture](#post-picture), which may be missing while the text is not; [`names`](#shorter-names-for-one-post) gives shorter names for this answer only; `409 {"reason": "rows_changed"}` when an id is not among its rows, as after a sync; `400 {"reason": "name_invalid"}` for a name that is blank or over 60 characters, or `"name_row_not_in_post"` for one for a row that is not in `rows`; `400 {"reason": "rows_invalid"}` when not of this shape |
| `GET /admin/weekend-post/setup` | `calendar.post.configure` | what is set for the first post: `200 {"mail", "background", "home_venues", "recipients"}`. `mail` is `configured`, `test_inbox` or `missing` (also when the stored password cannot be read), `background` whether one is uploaded, `home_venues` and `recipients` how many there are |
| `POST /weekend-post/mail/preview` with `{"rows"}` and, if wanted, `names` and `text` | `calendar.post.send` | [the mail as it will arrive](#mailing-from-the-tile): `200 {"saturday", "sunday", "from", "recipients": {"count", "addresses"}, "subject", "text", "png_base64", "picture_refused", "picture_refused_game", "picture_refused_side", "picture_refused_row", "no_picture_line", "checks"}`; `409 {"reason": "rows_changed"}`; `400 {"reason"}` `"name_invalid"`, `"name_row_not_in_post"`, `"text_too_long"` (over 5,000 characters) or `"rows_invalid"` |
| `POST /weekend-post/mail/send-to-me` with the same body | `calendar.post.send` | sends it to the caller's own address: `200 {"result", "reason"}`; `409 {"reason"}` with `"rows_changed"` or the code of a [check](#the-checks) that blocks; `400` as the preview |
| `POST /weekend-post/mail/send-to-all` with the same body and `saturday`, `sent_at` | `calendar.post.send` | sends it to the list: `200 {"result", "reason"}`; `409 {"reason"}` as for yourself, or `"weekend_changed"`, `"sent_since"` or `"sending_under_way"`; `400` as the preview, and `"request_invalid"` when not of this shape |
| `GET /weekend-post/mail/sendings` | `calendar.post.send` | `200 {"sendings": [{"saturday", "result", "reason", "by"}], "held"}`, the last five weekends; `by` is the name of who sent it by hand, else `null`; `held` is `{"saturday", "reason", "game", "side"}` of the held weekend that has not started, else `null` |
| `GET /admin/weekend-post/settings` | `calendar.post.configure` | `200 {"home_venues": [...], "post_template", "line_template", "day_template"}`; until saved, the venues are empty and the templates the defaults |
| `PUT /admin/weekend-post/settings` with any of those fields | `calendar.post.configure` | `200` with the settings as stored; a field that is left out stays as it was. Spaces around a venue's name are removed, and blank names and repeats (ignoring case and extra spaces) are dropped. `400 {"reason": "post_placeholder_unknown"}`, `"line_placeholder_unknown"` or `"day_placeholder_unknown"` for a template with a placeholder it does not have, and nothing is saved; `400 {"reason": "settings_invalid"}` when not of this shape |
| `GET /admin/weekend-post/mail` | `calendar.post.configure` | `200 {"enabled", "weekday", "subject_template", "recipients": [{"id", "address"}], "held_recipients": [{"id", "address"}]}`, each list in the order its addresses were added |
| `PUT /admin/weekend-post/mail` with any of `enabled`, `weekday` and `subject_template` | `calendar.post.configure` | `200` with the settings as stored, without the recipients; a field that is left out stays as it was. `400 {"reason": "weekday_invalid"}` outside 1 (Monday) to 7 (Sunday), `"subject_empty"`, `"subject_too_long"` (over 150 characters, with `{date}` counted as written), `"subject_brace_stray"` (a `{` or `}` that is not part of a placeholder, such as an unclosed `{date`), `"subject_placeholder_unknown"` (the subject has only `{date}`, and its older name `{datum}`) or `"settings_invalid"` (not of this shape) |
| `POST /admin/weekend-post/mail/recipients` with `{"address"}` | `calendar.post.configure` | `201 {"id", "address"}`, the address without spaces around it. `400 {"reason": "address_invalid"}` for what is not one bare `name@domain`; `409 {"reason": "recipient_taken"}` for one on the list, ignoring case, or `"recipients_full"` when there are 50 |
| `DELETE /admin/weekend-post/mail/recipients/{id}` | `calendar.post.configure` | `204`; `404 {"reason": "not_found"}` |
| `POST /admin/weekend-post/mail/held-recipients` and `DELETE .../held-recipients/{id}` | `calendar.post.configure` | those told when the mail is held, as the two routes above |
| `GET /admin/weekend-post/look` | `calendar.post.configure` | `200` with the fields of [the look](#the-look); until saved, the defaults |
| `PUT /admin/weekend-post/look` with those fields | `calendar.post.configure` | `200` with the look as stored and `sample_refused`. The sample is then drawn with it, see [the sample](#the-sample): `sample_refused` is `null` when it was stored, else why not, and the look stays saved and the old sample stays. The whole look is replaced: a field that is left out gets its default. `400 {"reason"}` for a value that is refused, see [the look](#the-look), and nothing is saved; `400 {"reason": "look_invalid"}` when not of this shape |
| `POST /admin/weekend-post/preview` with those fields and `games` | `calendar.post.configure` | `200 {"png_base64", "picture_refused", "picture_refused_game", "picture_refused_side", "picture_refused_row"}`: a PNG in base64 of that look, saved or not, with `games` made-up games, their opponents named in [the language](#the-language-of-the-weekend-post) (a whole number from 1 to 12, `5` when left out; `400 {"reason": "games_out_of_range"}` for another number) on the stored background, and `picture_refused` as for [the post picture](#post-picture). It stores nothing. Refuses a look as `PUT` does |
| `GET /weekend-post/sample` | `calendar.post` | the sample, a PNG, with `Cache-Control: no-cache` and `X-Content-Type-Options: nosniff`; `204` with no body before any sample is stored |
| `GET /admin/weekend-post/venues` | `calendar.post.configure` | `200 {"venues": [{"venue", "count"}]}`: the venues of the stored matches and cups from today (the club's date) to 56 days ahead, of every status, the most used first. A game without a venue is not counted |
| `POST /admin/weekend-post/background` with the picture as the body | `calendar.post.configure` | `204`; the picture takes the place of the background there was, and [the sample](#the-sample) is drawn anew on it when a look is saved; a sample that cannot be drawn does not fail the upload. PNG, JPEG or WebP, told by its first bytes: `415 {"reason": "unsupported_image"}` for anything else, SVG too; `413 {"reason": "image_too_large"}` over 5 MB |
| `GET /admin/weekend-post/background` | `calendar.post.configure` | the stored picture, with `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`; `204` with no body before any upload |

### Rows of the post

`GET /weekend-post` answers the home games of next weekend: the stored events of kind `match` or `cup`, of every
origin, on its Saturday and Sunday (the club's dates) whose venue contains one of the home venues, made into rows as by
[post render](#post-render). `days` is `[{"date", "rows"}]`, only days with a row, and a row is
`{"id", "starts_at", "venue", "host", "opponent", "chips", "series"}`: `id` is the game's number, or
`<id>+<id>` for an internal game, `chips` are our team or teams (none for a match of the feed without a team), and `host`, `opponent` and
`series` can be `null`. A row without chips has the two sides of its game, `host` at home and
`opponent` away; `host` is `null` on every other row. `left_out` is `{"cancelled", "all_day"}`, the home games that are not among the rows.
`venues_set` is `false` while no home venue is saved; no game is then a home game.

### Post text

The text is made from three templates, saved on the Text and venues tab. A `{name}` in one is replaced
by:

| Template | Placeholders | Default |
|---|---|---|
| post | `{days}`: each day's heading and game lines, a blank line between days | `🏀 This weekend's home games! 🏀`, `{days}`, `Come and cheer! 📣`, a blank line between; in Swedish `🏀 Helgens hemmamatcher! 🏀` and `Kom och heja! 📣` |
| game line | `{time}`, `{home}`, `{away}`, `{team}`, `{opponent}`, `{venue}`, `{series}`; `{home}` is our team and `{away}` whom it meets, as drawn. For a game without one of our teams, `{home}` and `{away}` are its two sides as the game has them; a side it does not name goes together with the dash beside it | `{time} {home} – {away}` |
| day heading, also used in the picture | `{weekday}`, `{Weekday}`, `{day}`, `{month}`, `{monthnum}` | `{Weekday} {day} {month}` |

The names of weekdays and months, and the post template while none is saved, are those of
[the language in force](#the-language-of-the-weekend-post).

### Post picture

`png_base64` is a PNG of the rows, drawn on the stored background and of its size, in base64. The
day headings are made with the stored day heading template, and the look is [the saved one](#the-look).

The text of the post comes back even when the picture cannot be drawn: `png_base64` is then
`null` and `picture_refused` says why, and with a picture `picture_refused` is `null`. The cause of
`render_failed` is logged. With `row_too_wide_for_area`, `picture_refused_game` names the first game
whose row is wider than the area, as `Saturday 10:00 P12 – North IF`, `picture_refused_row` is the
id of that row, and `picture_refused_side` says which of its names to shorten: `home` (the home team) or
`away` (whom it meets). It is `home` when the home team's name alone is past the area's edge, or is the
wider of the two. Else all three are `null`.

| `picture_refused` | why | the page says |
| --- | --- | --- |
| `no_background` | no background is stored | No background uploaded yet |
| `too_many_games_for_area` | the list does not fit even at the smallest font size, and no game's row is wider than the area | Too many games for the area: untick some or make the area bigger |
| `row_too_wide_for_area` | a game's row is wider than the area even at the smallest font size, however few games there are | The text of *game* is too wide for the area. Write a shorter one for the home team (or the opponent) under Name in this post at the game, or untick the game. |
| `render_failed` | the stored background cannot be decoded, or drawing failed otherwise | The picture could not be drawn |

### Shorter names for one post

A team's name that is too wide for the picture can be shortened for one post. `names` is by row id,
each with `home` (the side drawn as our team, or the home side of a game without one) and/or `away` (the side drawn as whom it meets, which
in an internal game is our second team):

```json
{"rows": ["123"], "names": {"123": {"away": "North"}}}
```

A name is 1 to 60 characters, without the spaces around it. It is used in the picture and the text
of that answer. Nothing is stored: the calendar keeps the full names. A side that a row does not
have stays without. The colour of a chip follows the name as drawn, so a shorter team name that no
longer starts with a [team prefix](#the-look) gets the other colour.

### The look

One look, set on the Picture tab, is used for the picture on the page and, for the options
left out, by [post render](#post-render). What the fields mean, their ranges and their defaults
are those of the options there.

| Field | Is the option | Refused with `reason` |
| --- | --- | --- |
| `area_left`, `area_top`, `area_width`, `area_height` | `--area` | `area_out_of_bounds` |
| `font` | `--font` | `font_unknown` |
| `colour1`, `colour2` | `--colour1`, `--colour2` | `invalid_colour_colour1`, `invalid_colour_colour2` |
| `text_colour` | `--text-colour` | `invalid_colour_text` |
| `team_prefixes` | `--prefixes` | |
| `panel_colour`, `panel_opacity` | `--panel-colour`, `--panel-opacity` | `invalid_colour_panel`, `panel_opacity_out_of_range` |
| `opponent_weight`, `date_weight` | `--opponent-weight`, `--date-weight` | `opponent_weight_unknown`, `date_weight_unknown` |
| `row_spacing`, `heading_size` | `--row-spacing`, `--heading-size` | `row_spacing_out_of_range`, `heading_size_out_of_range` |

| `auto_adjust` (`true` or `false`) | `--auto-adjust` | |

A number may be written as a number or as text, and reads back as it was written.

`auto_adjust` is the switch **Adjust to the number of games**. It is on in a look that was never
saved, and when a `PUT` leaves it out; a look saved before the switch existed has it off. When it
is on, the picture is in [the standard layout](#the-standard-layout): the stored area, row
spacing, heading size and weights are kept, and checked as usual, but not used.

#### The standard layout

With the switch on, an admin uploads a background made for the layout and sets only the font, the
colours, the team prefixes and, if wanted, the panel behind the list.

The background is **square**, with the **right side free from 44 % across**, where the list goes.
The left side and the top-left corner are free for the club's own headline and logo. A background
that is not square is drawn on all the same, with the areas stretched; the tab warns about it.

| Rows | Area (left, top, width, height) |
|---|---|
| 1–4 | `54,20,42,64` |
| 5–12 and more | `44,10,52,80` |

Row spacing and heading size are those of [Auto-adjust](#auto-adjust), and the opponents and the
date (day number and month) are in regular weight, the weekday in bold.

## Commands

| Command | Permission | Does |
|---|---|---|
| `skali calendar source list` | `calendar.configure` | the sources, by name, without their addresses |
| `skali calendar source add <name> --url <address> [--team-suffix] [--cup-word]… [--practice-word]… [--sync-daily true\|false]` | `calendar.configure` | adds a source |
| `skali calendar source edit <name>` with any of those options and `[--name <new>]` | `calendar.configure` | changes what is given; the rest stays |
| `skali calendar source remove <name> [--yes]` | `calendar.configure` | with `--yes` deletes the source; without it says what would go |
| `skali calendar event add --start <time> --end <time> [--title] [--kind] [--team] [--venue] [--description] [--home] [--away] [--series] [--gathering <time>]` | `calendar.edit` | adds a manual event; `--kind` is `event` unless given; `--title` may be left out of a match or a cup with `--home` and `--away` |
| `skali calendar event edit <id>` with any of those options | `calendar.edit` | changes what is given; the rest stays |
| `skali calendar event delete <id>` | `calendar.edit` | deletes the manual event |
| `skali calendar post render --out <path> [options]` | `calendar.post.send` and `calendar.post.configure` | draws the home games of a weekend on the background and prints the post text, see [post render](#post-render) |
| `skali calendar post send [--rows <ids>] [--name <row>:home=<name>]… [--text-file <path>] [--to-everyone [--yes]]` | `calendar.post.send` | prints the [checks](#the-checks) and mails the post to yourself, or with `--to-everyone` to the list; see [mailing from the tile](#mailing-from-the-tile) |
| `skali calendar sync <name> [--file <feed>] [--dry-run] [--confirm] [--json]` | `calendar.sync` | syncs the source from its address, or from a saved file; `--dry-run` writes nothing and prints what would change. Both print the events they skipped |

`source list`, `source add`, `source edit` and `source remove` take `--json`, and so do the `event`
commands, which then print what the routes answer.

### post render

Draws the weekend post. It reads the stored games of the weekend and stores nothing.

```
just run demo calendar post render --as ann@club.example \
  --out post.png \
  --venues "Sport Hall" --weekend 2027-02-06 \
  --prefixes F,D --area 50,15,45,75 --font Oswald --panel-opacity 60
```

The PNG, of the background's width and height, goes to `--out`, and the post text to stdout. A
relative path is taken from the folder the command is run in.

A look option that is left out is as [the saved look](#the-look) has it; the values in the last
column are those of a look that was never saved, with auto-adjust off. A look that was never
saved has it on, so the areas and weights are then those of
[the standard layout](#the-standard-layout).

| Option | Is | Without it |
|---|---|---|
| `--background <path>` | the picture to draw on, PNG, JPEG or WebP, told by its first bytes; SVG is refused | the stored background; refused when there is none |
| `--out <path>` | required: where the PNG is written | |
| `--venues <names>` | the home venues, comma-separated. A game is a home game when its venue contains one of them, ignoring case and extra spaces | those saved on the Text and venues tab; with none saved, no game is a home game |
| `--name <row>:home=<name>`, `--name <row>:away=<name>` | a [shorter name](#shorter-names-for-one-post) for that side of a row, in this picture and text only; may be given several times. A row's id is its game's, or `<id>+<id>` for an internal game, and the message of a row that is too wide says which to give | the names of the calendar |
| `--weekend <date>` | any date of the weekend: a weekday gives the coming one, a Saturday or Sunday its own | the next weekend, as for the tile `weekend-post` |
| `--games <path>` | the games of this JSON file, `{"games": [...]}` with the fields of [an event](#reading-events), instead of the stored ones; only those starting that weekend are drawn | the stored matches and cups |
| `--font <name>` | `Inter`, `Montserrat`, `Oswald`, `Roboto Condensed`, `Bebas Neue` or `Titillium Web` | `Inter` |
| `--colour1 <#rrggbb>`, `--colour2 <#rrggbb>` | the chips of the teams with a prefix, and of the others; the text on a chip is dark or white, whichever contrasts better | `#d9dee5`, `#4a5564` |
| `--prefixes <list>` | comma-separated: a team whose name starts with one, ignoring case, gets colour 1 | every team gets colour 2 |
| `--text-colour <#rrggbb>` | the headings, times and opponents | `#ffffff` |
| `--opponent-weight regular\|semibold\|bold` | how heavy the opponents' names are; Bebas Neue has no SemiBold and draws `semibold` in bold | `semibold` |
| `--heading-size <percent>` | the size of the day headings, in percent of the usual one (1.25 times the text of a row), a whole number from 80 to 200. The heading's line grows with it, so the rows keep their distance to it. A large heading can make the text smaller, or the list be refused as too long | `100` |
| `--date-weight regular\|semibold\|bold` | how heavy the heading's text other than the weekday is: the day number, the month and any text of the day template. `{weekday}` and `{Weekday}` stay bold, so `regular` gives "**Lördag** 6 feb"; a template without a weekday is all in this weight. Bebas Neue has no SemiBold and draws `semibold` in bold. The post text does not change | `bold` |
| `--panel-colour <#rrggbb>` | the colour of a panel behind the list | `#000000` |
| `--panel-opacity <0-100>` | how opaque the panel is, in percent. Above 0 it is a rounded rectangle under the text. It has the list area's width and follows the list, not the area: it starts at the area's top (with `--auto-adjust` the list and its panel are centred instead) and ends a padding below the last row. The list keeps that padding inside it | `0`, no panel |
| `--row-spacing <percent>` | the height of a game's row, in percent of the usual one, a whole number from 90 to 300 (below 90 the chips of neighbouring rows would touch): `150` gives rows half again as tall. The day headings and the gaps between days stay. With a large spacing on a small area the text gets smaller, or the list is refused as too long | `100` |
| `--area <left,top,width,height>` | where the list goes, in percent of the picture | `50,0,50,100`, the right half |
| `--auto-adjust` | picks row spacing, heading size and area by the number of rows, and centres the list, see [Auto-adjust](#auto-adjust) | as the saved look; on in a look that was never saved |
| `--area-many <left,top,width,height>` | the area of a weekend of 5 rows or more with `--auto-adjust`, written and checked like `--area`. Without auto-adjust it is not used | the area of `--area`; without that either, `44,10,52,80` |
| `--post-template <text>` | the post template, see [Post text](#post-text) | the stored one |
| `--line-template <text>` | the game line template | the stored one |
| `--day-template <text>` | the day heading template | the stored one |
| `--language sv\|en` | the language of the weekday and month names and of the templates that are not saved | the language in force |

#### Auto-adjust

The number of home games differs from weekend to weekend. With `--auto-adjust` the number of rows
(an internal game is one row) is rounded up to 2, 4, 6, 8, 10 or 12, which gives:

| Rows | Row spacing | Heading size | Area |
|---|---|---|---|
| 2 | 190 | 150 | few |
| 4 | 170 | 145 | few |
| 6 | 140 | 130 | many |
| 8 | 130 | 130 | many |
| 10 | 95 | 110 | many |
| 12 | 90 | 105 | many |

- More than 12 rows are set as 12: the text gets smaller, or the list is refused as too long.
- The saved areas, row spacing, heading size and weights are not used. A `--row-spacing`,
  `--heading-size`, `--opponent-weight` or `--date-weight` that is given wins.
- Without `--area` and `--area-many` the areas are those of
  [the standard layout](#the-standard-layout): `54,20,42,64` for few rows, `44,10,52,80` for
  many. For another background, give your own: with `--area` and no `--area-many` every weekend
  is in `--area`; with only `--area-many`, few rows are in the standard area.
- Without the weight flags the opponents and the date are in regular weight.
- The list, with its panel if it has one, is in the middle of the area from top to bottom, not at
  its top.
- A saved look with the switch on is auto-adjusted without the flag too; no flag turns it off.

```
just run demo calendar post render --as ann@club.example \
  --out post.png --auto-adjust
```

#### What is drawn

- Cancelled and all-day games are left out.
- The two entries of an internal game are one row with two chips. They are two home games of
  different teams with the same start and venue; `home` and `away` are not compared, as the two
  entries can name the teams differently. This assumes that a home venue has one game at a time.
- The opponent is the side of `home` and `away` that does not end with the entry's team, when
  only one of them does (`ABC P12` against `Guest FK` for our P12). Otherwise it is the side whose
  club is in fewer of the weekend's games, since our own club is in all of them; `away` when both
  are in as many, since we are the home side at our own venue. A side's club is its first word, or
  its first two when the first has at most three letters (`IK North`), once the entry's team is
  taken off its end, so that our teams count as one club under different names.
- A game without one of our teams has no chip and no opponent of ours: it is drawn and written with
  both sides as the game has them, `South BK – West IBK`.
- The text is as large as fits the area. A list that does not fit at the smallest size is refused:
  "too many games for the area: untick some or make the area bigger", or, when a game's row is
  wider than the area, "the text of *game* is too wide for the area: give a shorter name with --name
  *row*:*side*=<name>, untick the game, make the area wider, choose a narrower font, or leave the
  club's name off the team with the source's Team suffix". The suffix is `--team-suffix` of
  `source add` and `source edit`.
- A weekend without home games, an unknown placeholder, a bad colour, area (of either kind), font, panel opacity,
  opponent weight, row spacing, heading size or date weight is refused, with a non-zero exit, and
  nothing is written.

## Jobs

The tick: see [Scheduled syncs](#scheduled-syncs), and after them [the weekly mail](#the-weekly-mail).

### The weekly mail

While the weekly mail is on, the tick mails the post of the first weekend that starts after the
sending day: the chosen weekday, by the dates of [the club's timezone](#the-clubs-timezone). It is
sent by the first tick on or after that day, so from a Sunday the weekend is that of six and seven
days later, and a tick on the Monday or Tuesday after still sends that weekend's post. Once the
weekend has started it is not sent. Each weekend is sent once, also when two ticks run at the same
time. A tick that finds a sync of a source already
running, by another tick or "Sync now", leaves the mail to a later tick: that sync's events are
not there yet.

Each [recipient](#data) gets a mail of its own:

| Part | Holds |
|---|---|
| Subject | the subject template, with `{date}` as the two days, such as `3–4 January` (`31 May–1 June` across two months). Until one is saved: `Home games, {date}`, in Swedish `Hemmamatcher helgen {date}`. `{datum}`, which the placeholder was called before, still works |
| Text | `Here is this week's post about the home games.`, in Swedish `Här är veckans inlägg om hemmamatcherna.`, a blank line, and the [post text](#post-text) of every home game of the weekend |
| Attachment | the [picture](#post-picture) of the same games as `home-games-<the Saturday>.png`, in Swedish `hemmamatcher-<the Saturday>.png` |

The weekly mail never goes without its picture. When the picture cannot be made, the weekend is
`held`: the recipients get nothing, and each tick tries again until the weekend starts. Once the
picture can be made the mail is sent as usual, unless someone has sent to everyone by hand first.
Those on the list **Tell when the weekly mail is held**, or every admin when the list is empty, are
mailed once a weekend: the weekend, why (no background picture, the games do not fit, or in which
game the home team's or the opponent's name is too wide) and the address of the Weekend post page, from
`SKALI_PUBLIC_URL`. The mail and the page also say what to do: a missing background is
uploaded, after which the weekly mail goes; anything else is mailed by hand, as a shorter name is
for one send only. A telling mail that reaches nobody is tried again by the next tick. A weekend
that some recipients have got already is not held: while its picture cannot be made, nothing is
sent to those it missed and it stays `partly_failed`.

The post is made of the events stored at the time, with the saved templates, look and background.
Each weekend's sending is recorded with one of these results:

| Result | When | Tried again |
|---|---|---|
| `sent` | every recipient got the mail | no |
| `partly_failed` | some got it and some did not; the reason is the first failure's | by the next tick, to those that failed only, until the weekend starts |
| `failed` | nobody got it; with the reason, such as `mail is not configured` | by the next tick, to the whole list, until the weekend starts |
| `no_games` | the weekend has no home games; nothing is sent | no |
| `no_recipients` | the list is empty; nothing is sent | no |
| `held` | the picture cannot be made; nothing is sent to the recipients | by each tick, until the weekend starts |
| `interrupted` | the database failed or the program stopped before the result was written, so the mail may not have reached everyone. It is not a stored value: a sending with no result is listed so from an hour after it began, and until then not at all, as it may still be under way | no |

A failure that is recorded is not an error of the tick. The exit code is non-zero when the post
could not be made, and the next tick tries again, or when the database fails.

### Mailing from the tile

The routes under `/weekend-post/mail` and `skali calendar post send` mail the post as the sender has
set it up: the ticked rows, the [shorter names](#shorter-names-for-one-post) and the edited text,
with the picture of those rows. The weekend is the `weekend-post` page's: on a Saturday or Sunday
the current one, not the weekend the weekly mail sends next. Without `text` the
written post text is mailed. The mail is otherwise that of [the weekly mail](#the-weekly-mail), but
it can go without a picture, and then says why in a line of its own, before the post text:
`The picture could not be made:` and `there is no background picture.`,
`the games do not fit in the picture's text area.` or `the picture could not be drawn.`, in Swedish
`Bilden kunde inte göras:` and `det finns ingen bakgrundsbild.`,
`matcherna får inte plats i bildens textyta.` or `bilden gick inte att rita.`

A send to yourself is not recorded as the weekend's sending. A send to everyone is, with who sent
it, so the weekly mail does not send that weekend again, and it replaces a `no_games`,
`no_recipients`, `held`, `failed` or interrupted sending. When the post has already gone out (`sent` or
`partly_failed`) sending again is up to the sender; those who got it before count as reached, so a
failure then is tried again for those it missed only. An empty list or a weekend without home games
sends and records nothing. A second press, or a press while the tick is sending, sends nothing.
The command takes all the weekend's rows without `--rows`,
and `--to-everyone` only says what it would do unless `--yes` is given.

### The checks

The preview gives `checks`, a list of `{"code", "blocks"}`; every send checks again.

| Code | Blocks a send | Also gives |
|---|---|---|
| `mail_not_configured` | yes | |
| `mail_password_unreadable` | yes | |
| `test_inbox` | no | |
| `no_recipients` | to everyone only | |
| `no_home_games` | yes | |
| `no_rows` | yes | |
| `no_background` | yes | |
| `row_too_wide_for_area` | yes | `game` and `side` (`home` or `away`) |
| `too_many_games_for_area` | yes | |
| `render_failed` | yes | |
| `sent_already` | no | `sent_at`, `by` (a user's name, `null` for the weekly mail) and `reached` (how many got it) |

## Pages

| Route | Tile | Shows |
|---|---|---|
| `/calendar` | `calendar` | the club calendar, see [The calendar page](#the-calendar-page) |
| `/calendar/team` | `team-calendar` | the team calendar: [the calendar page](#the-calendar-page) with a team picker above its filters, filled from `GET /team/teams`. Nothing is read until a team is picked. It has no switch for club events. Calls `/team...` only |
| `/calendar/games` | `games` | the game schedule: [the calendar page](#the-calendar-page), opening in its list, with the matches and cups only. Calls `/games...` only |
| `/calendar/admin` | `calendar-admin` | three tabs: Sources, with add, change and delete, Teams, see [Teams](#teams), and Game changes, with the responsible user and the tight margin, see [Send request](#send-request) |
| `/calendar/weekend-post-admin` | `weekend-post-admin` | three tabs: Picture, Text and venues, and Recipients and weekly mail, see [The settings tabs of the weekend post](#the-settings-tabs-of-the-weekend-post). Calls `/admin/weekend-post...` only |
| `/calendar/weekend-post` | `weekend-post` | next weekend's post in three steps, see [The Weekend post page](#the-weekend-post-page). Calls `/weekend-post...` only |
| `/calendar/sync` | `calendar-sync` | each source with "Sync now", whether it syncs daily and its last runs, with the events each skipped |

## The Weekend post page

Three numbered steps, and **Sent lately** at the foot: the last five weekends with how each went, who sent it by hand and, for a failed one, why; a held one says "Held: the picture did not fit". While a weekend that has not started is held, the top of step 1 says so, with the reason, to one who may send.

1. The weekend's Saturday and Sunday, and **Generate**, which lists its home games by day, each with a checkbox, all ticked, and says how many were left out. When a row is too wide for the picture it is marked **Too wide**, with **Name in this post** for the name to shorten, filled in with the full name; after **Use this name** the row, the text and the picture use the shorter one until **Generate**. When a listed game is no longer among the weekend's, the list is read again and the page says so. It says so when there is no home game at our venues, and when no home venue is set yet.
2. Before **Generate**, [the sample](#the-sample), or "No sample yet". Then the [picture](#post-picture) of the ticked games with **Download picture**, and their post text in a box to edit, with **Copy text**. Both are made anew when a tick or a name changes, and edits are not saved. When there is no picture the page says why in its place; the text is there in every case.
3. The mail as it will arrive: from (the sender's name, when one is set, with the address), to with every address, subject, text and picture, or the mail's line that says why there is none. It is made anew shortly after a change. [The checks](#the-checks) stand above it, those that block a send as errors. **To me first** mails it to the sender. The red **To everyone** asks first, in a dialog that names the weekend, the number of games and of recipients and repeats the warnings, and asks a second time when the weekend's post has been sent already. Nothing can be sent while the mail shown is not the one that would go.

Step 3 and **Sent lately** are only for one who may send (`calendar.post.send`): a visitor, where the tile is granted to the public, gets steps 1 and 2.

The page has no links to the settings, so one granted only `weekend-post` sees none.

The tile's card says where next weekend stands, to one who may send: "Weekly mail held", in the accent colour, while a weekend that has not started is held; else "Sent for <days>" once it has gone to everyone; else "Not ready: settings missing", in the accent colour, when the mail server, the background, the home venues or the recipients are missing; else the days with their number of home games.

## The settings tabs of the weekend post

First on the page is **Before the first post**, with "n of 4 done": the mail server, the background, the home venues and the recipients, each done or missing in a few words. A test inbox is not done. A missing mail server links to the General page, for an admin only; the others open their tab, and the tab has a dot while its item is missing. When all four are done the list folds to **Everything is set up**.

**Picture** uploads the background, refusing in words a file that is no PNG, WebP or JPEG or is over 5 MB, and shows the stored one. Below it is the look: the switch **Adjust to the number of games**, then the list area as four numbers, the font, the colours, the team prefixes, the weights, the heading size, the row spacing and the panel behind the list. With the switch on, the list area, the weights, the heading size and the row spacing are hidden and a hint says what background [the standard layout](#the-standard-layout) needs. Above the look is a preview with 1 to 12 made-up games, as chosen, that outlines the list area (with the switch on, both standard areas), warns when the switch is on and the background is not square, and is drawn anew shortly after a change, saved or not; **Save look** stores it, and a refused value is said at its field. Saving also draws the sample, and the page says "Look saved and sample updated.", or "Look saved." and why the sample was not drawn.

**Text and venues** has the three templates of the post text, with their placeholders, and why one is refused; then the home venues, one a line, and below them the venues of the games of the next 8 weeks with their counts.

**Recipients and weekly mail** sets up the weekly mail: whether the post is mailed every week, on which day and
with what subject; and the recipients, added one at a time and removed by row; and **Tell when the weekly mail is held**, a second such list. Nothing is sent from
here: that is done on [the Weekend post page](#the-weekend-post-page). See
[the weekly mail](#the-weekly-mail) for what is sent.

### The sample

The sample that the `weekend-post` page shows is the saved look drawn with 5 made-up games, their opponents named in [the language](#the-language-of-the-weekend-post), on the stored background. It is drawn when the look is saved, and anew when a background is uploaded and a look is saved. It takes the place of the one there was. When it cannot be drawn the one there was stays, for one of these reasons: `no_background`, `too_many_games_for_area`, `row_too_wide_for_area` or `render_failed`.

## The calendar page

Four views of the same events, picked in a row above them: **List**, **Day**, **Week** and
**Month**. The club calendar and the team calendar open in the week, the game schedule in the list.

The **list** is grouped by day, each row led by its time and marked with its team, with its colour
before the title, its kind and,
for a `manual` event, "Added in skali". A cancelled event is struck through and marked. The list
starts today and reads 50 events at a time: "Show later events" reads on, and "Earlier" reads back.

**Day**, **week** and **month** show one period, from Monday in a week and a month, with
"Previous", "Today" and "Next". Each reads everything of its period. Events are grey, each with its
team's [colour](#team-colours) as a dot, and a cancelled event is struck through. A day and a week
write the kind of each event small.
- A day and a week are a grid of hours, at least 08 to 20. Events that overlap sit side by side;
  all-day events and those that end on a later day sit in a row at the top. Where there is no room
  for seven columns, a week is the list grouped by day.
- A month writes no kind, so that its days stay low.
- A month shows each day's first three events and "+N more", or on a narrow screen a dot for each
  team's colour, and a grey one for club events. A tap on a day opens it in the day view.

Teams are picked in a dropdown, several at a time. Closed, it is one line: the names of one or two,
else the first and how many more. Open, it is a list with a box for each team, a field that narrows
it as you type, and "Clear all". Each team has its colour's dot, in the list and in the closed line.
The club calendar and the team calendar have it at the top of the page, and the game schedule under
"Filters". The team calendar lists nothing until a team is picked; on the club calendar nothing
picked shows every team, and where no team is in the calendar it has no dropdown. What is picked
narrows every view.

Under "Filters" are also the season, the kinds, where an event was added and whether club
events show. Nothing picked or ticked shows everything. A season that is over is listed from its first day, which is
also where the other views then go.
While "Filters" is closed it says how many filters narrow the list, as in "Filters (2)": teams
picked under it,
season, kinds and where an event was added count once each when something is chosen, and club events
when they are left out. The teams of a dropdown at the top of the page do not count.

"Today" is the day in skali's timezone, which `GET /timezone` tells, not in the reader's: the day
that is marked, the "Today" button and the day the list starts on.

The filters and the view are saved, one of each to every user and tile, and are in place when the
page is opened again: a logged-in user's on the server, a visitor's in the browser's local storage
under the tile's id, both as `{"teams", "season", "kinds", "origins", "club_events", "view"}`. Each
change is saved at once. Where it cannot be saved, the page says so and what is shown stays;
"Save again", or any later change that is saved, takes the message away. The game schedule also keeps [the picked coaches and its boxes](#picks-on-the-game-schedule),
as `"coaches"`, `"clashes"`, `"other_halls"` and `"requests"`, each left out by the server when nothing is picked or
ticked, and its [own links](#own-links) as `"links"`, a list of `{"coach", "team"}`, left out when there are none. "Reset", under "Filters", clears what is saved but the links, which say who the reader is, and goes back to how the
page first opens. The date is not saved: a page opens on today, or on the first day of a saved
season that is over. A saved team or season that the page no longer has to pick from is dropped as
the page opens, and is gone from what is saved at the next change; when the teams or seasons cannot
be read, nothing is dropped. A visitor's saved filter is not moved to the server on login.

A click, a tap or Enter on an event opens its **details**, in all four views of the three pages:
beside the calendar where the window is 70rem or more, and else as a sheet from the foot, as at
1024 px, so that a week keeps its grid. They are for reading, for everyone with the tile: the full
title and the kind; the team, with its colour; of a game the home team and the away team; whether it is scheduled or
cancelled; the day, the start and the end (of an event over more days, the day and time of each), or
the day or days and that it lasts all day; when to gather, when that is not the start; the venue; the
series; and whether it was imported or added in skali. What the event lacks has no row. Under the
rows comes the description, of an imported event as of one added in skali, when there is one. It is
read as the details open, by [a route of its own](#reading-events), and only a logged-in user is
given it: a visitor is answered as for an event without one, so sees none and is not sent to log in.
Escape, "Close" and a tap outside close them, and the focus goes back to the event. Where a month is
narrow it shows dots and no events, and a week folds events that are too many into one button: they
are opened from the day. In a month a tap elsewhere on a day still shows the day.

A holder of `calendar-edit` has "Add event" (in the game schedule "Add game") at the top of each
of the three pages, and "Edit" and "Delete" on every event added in skali: in its details, on its
row in the list and in a week too narrow for columns, and under the grid of a day, a week or a
month, in a list headed "Added in skali". "Edit" opens the event's form: from the details in the same pane or sheet, in place of them,
and from a row on the page. The form of an event that is there has "Delete" beside "Save" and
"Cancel", and Escape in the form does as "Cancel" does. From the pane, "Cancel", Escape and "Save"
show the details again, with the focus on "Edit".
An imported event has neither. A tap on an empty
hour of a day or a week adds an event then. The form
starts with the day of the view (in the list, the day it starts on); the tapped hour, else 18:00, for one hour; the team picked in the
team calendar (the first of several), else the one team the filter has; and the kind `match` in the
game schedule. The team is picked from the names of the page or typed. A save without a title is not
sent, unless it is of a match or a cup with both its teams: the form says what is missing under the
title and each empty team, in its own words rather than the browser's, and the focus goes to the
first of those fields, which is read out with its error. A deletion is asked about first.

The team calendar is the same page. Its teams are picked above "Filters" rather than under it,
it lists nothing until one is picked, and it has no switch for club events: they are always in it.

On every page, an empty list with teams picked and no other filter on says "Nothing planned for this
team", or "these teams", also a week that is a list because it is narrow.

On every page with a team picked and no other filter on (on the club calendar the teams are the
filter), a view that shows only club events says the same above them: in the list when nothing more
is ahead to read, of what is from today on, and in a day, a week or a month of that period. Another
filter could hide the teams' events, and the next page of the list could hold them, so it is not
said then.

The game schedule is the same page. It says "games" where the club calendar says "events", its
"Kinds" are Match and Cup, and it has no switch for club events.

It also marks the games that [clash](#clashes), in all four views, with the mark's word, whatever
the filters show. A game's details list its coaches and each clash, with the other game and, for a
logged-in user, the shared coaches; "Show that game" opens that game's details in their place.
"Next clashes" lists every coming clash with a game of the picked teams and of the picked coaches'
teams, the earliest first: in the column of the details while no game is open, and under the calendar
where the window is narrower than 70rem.

#### Picks on the game schedule

Above "Filters" stand, always in view:

- **Coaches**, chips with a search: a logged-in user picks whose games are listed. A visitor is told
  no coach names, so has no chips. A coach is listed by name; one person is one linked user, and a
  coach linked to no user is one person for each team. Where two people have the same name, each has
  their teams after it, as in "Kim Berg (P12)"; names that differ only in case or spaces are the
  same, as halls are. A linked coach is shown under their user name everywhere on the game
  schedule, whatever their coach rows are called: in the chips, in a game's details, in the shared
  coaches of a clash and in [group mode](#group-mode); one whom a team has in two rows is named
  once. A coach who is not linked keeps the name on their coach row.
- **Clashes** and **Same day in different halls**: a ticked box narrows the list to the coming matches and cups
  that match it, and with both ticked to those that match either. "Same day in different halls" is a
  match or a cup on a day on which its team, or one of its coaches, has games in two halls or more; a
  game without a venue is in no known hall.
- **No coach**, with two or more coaches picked: the games that [none of them can take](#group-mode).
  It is not saved with the filter.
- **Requests**, for the handler and for coaches: the games with a [request](#handling-requests) they
  follow. With another box ticked, the games of either.

With coaches picked, the teams of those coaches and the teams picked under "Filters" are listed
together, without games of no team, and the marks and the boxes go by the picked coaches and the
coaches of the picked teams: a clash of another coach of a listed game is not marked. With no coach
picked every coach is checked, also when teams are picked.

On the band, above the views, two counters say how many coming games there are of what is picked and
filtered, and how many of them have a mark; the boxes do not change them, and a cancelled or played
game is not counted. The **Clashes** button beside them opens the list with "Clashes" ticked.

With two or more coaches picked, a game that none of them can take is marked **No coach**, in place
of a clash mark, and each game that is given one says "Suggested coach" on its row, and in the day
and the week. Two more counters say how many games are without a coach and how many days they fall
on. A game's details say who is suggested and who is free, and for each busy coach their other game,
with "Show that game". Of a free coach who is not given a game, the details say why, and unless
it is an overlap, show the game that they are given. **Games without a coach**, the first twelve, stands where "Next clashes"
does.

#### Own links

Under the boxes, "Teams I also play in" opens the reader's own links, each a coach by name and a team
of the calendar, such as for a coach who also plays. A linked team's games are busy time for that
coach: in the marks, the two boxes, the counters and the coach picks of that reader only. No one
else's page changes, and no MCP answer does. A link does not make anyone a coach of the team in the
game's details.

A logged-in user's links are kept with the saved filter on the server, and deleted with the account.
Where a change cannot be saved, the page says so above the section, since the marks would leave the
new link out.
The name is that of a coach who can be picked, ignoring case, else of a new person, who is then among
the chips. A coach linked to no user is, with a link, busy with the coached team and the linked one.

A visitor's links are kept in the browser and sent in the body of `POST /games` and
`POST /games/clashes`, never in an address, so that the names typed are in no access log. They are not moved to the
server at login. A visitor's name is **never** matched with a coach of the club, since the marks
would then tell which teams that coach has
([ADR 0036](../../docs/adr/0036-a-module-depends-on-another.md) §5). A visitor's person is only what
the links say, so a visitor who coaches adds the coached team too, under the same name.

## MCP

Six read-only tools. `list_games`, `list_game_clashes`, `list_seasons` and
`list_weekend_home_games` take `calendar.games.read`, the others `calendar.read`, so opening the club calendar to the public does
not open the weekend's home games. An anonymous caller has them only when `games`, or `calendar`, is granted to the
public.

| Tool | Arguments | Gives |
|---|---|---|
| `list_events` | all optional: `team` and `kind` (arrays), `from`, `to`, `season`, `origin`, `club` (a boolean) and `limit` (50 without it, from 1 to 200) | the events, the earliest first, as [the API](#reading-events) gives them, with `id` and `origin` |
| `list_calendar_teams` | none | the team names, sorted |
| `list_games` | all optional: `team` (an array), `from`, `to`, `season`, `status` (`scheduled` or `cancelled`) and `limit` (50 without it, from 1 to 200) | the matches and cups, the earliest first, as [the API](#reading-events) gives them, with `id`, `origin` and `season`, the name of the season the game starts in |
| `list_game_clashes` | all optional: `teams` and `coaches` (arrays), `group` (a boolean), `from`, `to` | `games`, the coming matches and cups that [clash](#clashes), the earliest first, each with `clash`, its worst mark, and `clashes`, each with `mark` (`clash`, `tight`, `same-cup` or `not-final`), `coaches` and `with`, the other game in full; with `group`, also `group`, see below |
| `list_seasons` | none | the seasons that have games, the newest first, each with `name`, `starts_on`, `ends_on` and `teams`, those with games in it |
| `list_weekend_home_games` | optional: `weekend` (a date as `2027-02-06`: the weekend of that date, a weekday giving the coming one; without it next weekend, the one of the [weekend post](#rows-of-the-post); anything else is refused) | the home games of the weekend: `saturday`, `sunday` and `days`, only those with a game, Saturday first, each with `date` and `games`, the earliest first, each with `starts_at`, `ends_at`, `venue`, `teams`, `opponent`, `series`, `status` and `all_day`, and `host` on a game with empty `teams`; `ends_at`, `host`, `opponent` and `series` may be `null`, and times are ISO 8601 in the club's timezone. When no home venues are saved it is an error that points to the Text and venues tab, not an empty list |

The filters of `list_events` and `list_games` work as those of `GET /events`. Without `season` and `from` the list starts today, so
that an LLM asking for what is on is not given last year's.

`list_game_clashes` marks and narrows as the page does, by the same rules: `teams` and `coaches`
narrow as the picks there, and `from` and `to` narrow which games are listed, not which games can
clash with them. With `group`, which takes two or more coaches, `group.games` has the games that
need one of them, as in [group mode](#group-mode), each with `suggested`, `free`, `busy` and
`no_coach`. Coach names are only for a logged-in caller
([ADR 0036](../../docs/adr/0036-a-module-depends-on-another.md) §5): to one who is not, as every
caller of `/mcp` is today, each `coaches` of a clash is empty, and the arguments `coaches` and
`group` are refused with a reason. Nobody's own links are counted, and no request for a new time or
its comment is given.

`list_weekend_home_games` finds home games as the weekend post does: the venue contains a saved
home venue, ignoring case and extra spaces, and the two entries of an internal game are one game
with two `teams` and no `opponent`, unless one entry alone is cancelled. Unlike the post, it has the
cancelled and all-day events too; an all-day entry, such as a cup two of our teams play in, is one
entry per team.

A game without one of the club's teams, such as another clubs' match at a home venue, has empty
`teams`, and its two clubs as the game has them, `host` at home and `opponent` away: neither is the
club's team. A game with one of the club's teams has no `host`.
