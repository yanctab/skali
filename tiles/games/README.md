# Tile: games

The games of a club's seasons. An admin creates and deletes the seasons, sets where their games
come from and plans when they are to sync, `skali tick` syncs them on those dates, those who are
given the sync tile fetch a season's calendar with a button and see whether it is current, and
those who are
given the game schedule see the upcoming games, and those who are given the weekend post see the
days of next weekend and make the text of its post.

## Tiles

| Id | Title | Icon | Who gets it | On the panel when locked |
|---|---|---|---|---|
| `games` | Game schedule | `calendar-days` | granted by an admin, e.g. to all logged-in users; it may be granted to the public (its rule is public, ADR 0011) | locked |
| `games-sync` | Sync games | `refresh-cw` | granted by an admin, e.g. to the office group | locked |
| `weekend-post` | Weekend post | `image` | granted by an admin, e.g. to those who make the post; it may be granted to the public (its rule is public). It needs no grant of `games` | locked |
| `games-admin` | Games settings | `calendar-cog` | admins; it is meant to stay without grants | not at all (hidden) |

The weekend post is a tile of this module because it only presents the games (ADR 0024). Its
settings are on the "Weekend post" tab of `games-admin`, under `games.configure`, not in an
admin tile of their own.

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `games.read` | read the games and the seasons | public | `games` |
| `games.sync` | list the seasons with whether they have a source, and sync them | logged in | `games-sync` |
| `games.runs.read` | read a season's source settings without the calendar address, its sync dates and its run log | logged in | `games-sync` |
| `games.configure` | list, create and delete seasons, set their source and sync dates | logged in | `games-admin` |
| `games.post` | read next weekend and its home games as rows of the post, and have the post text written from them | public | `weekend-post` |

It is the grant of the tile that decides. The tiles are of two kinds:

- **Setup tiles**, `games-admin` and `games-sync`: their actions take a logged-in user by rule, so
  they cannot be granted to the public. `games-admin` is meant to stay without grants, which is
  what keeps other users out of `games.configure`.
- **The data tiles**, `games` and `weekend-post`: their rules are public, so an admin may grant
  each to the public, and a visitor who is not logged in then reads what it shows. Nothing is
  public until it is granted, and the grant of one does not open the other.

## Data

A season is half a year: spring is 1 January to 30 June, autumn 1 July to 31 December. Schema
`games`:

| Table | Columns |
|---|---|
| `season` | `id`, `name` (unique), `half` (`spring` or `autumn`), `year`, `starts_on`, `ends_on`, `source_kind`, `source_settings` (`jsonb`), `created_at`, `updated_at` |
| `planned_sync` | `season_id` (deleted with the season), `date`, `status` (`planned`, `done` or `failed`), `run_id` (the run that settled it, empty until the tick has synced for it), one row per season and date |
| `post_image` | `kind` (`background` or `sample`), `bytes`, `content_type`, `size`, `updated_at`; one row per kind |
| `game` | `id` (stays while the source's uid does), `season_id` (deleted with the season), `source`, `source_ref` (the uid), `kind`, `status` (`scheduled` or `cancelled`), `team`, `home`, `away`, `series`, `title`, `starts_at`, `ends_at`, `all_day`, `gathers_at`, `venue`, `synced_at`; unique on season, source and uid |
| `post_settings` | the settings of the weekend post, at most one row (`id` is 1): `home_venues` (names), `post_template`, `line_template`, `day_template` (each empty until saved, which means the default), `look` (`jsonb`, see [The look](#the-look); empty until saved), `updated_at` |
| `run` | `id`, `season_id` (deleted with the season), `trigger` (`manual` for the button, `cli` for the command, or `schedule` for the tick), `actor_user_id` (the user's id only, ADR 0016; empty for the tick), `started_at`, `finished_at`, `result` (`ok`, `failed` or `stopped`), `added`, `updated`, `cancelled`, `deleted`, `error` |

The source kind and its settings are both empty until an admin sets them.

Creating a season puts `games.season.created` in skali's audit log, with the season's id as
target and no details. Saving a source puts `games.season.source_set` there, with the season as
target and the source kind as its only detail. Saving the sync dates puts
`games.season.dates_set` there, with the season as target and no details. A sync that a user starts puts `games.season.synced` there, whatever its
result, with the season as target and the run's id and result as its details. A dry run, and a
sync that is refused before it becomes a run, leave no entry, and neither does a sync by the tick:
it is in the run log only. Deleting a season puts
`games.season.deleted` there, with the season's id as target and its `name` and number of stored
games (`games`) as details. Saving the weekend post's settings puts
`games.weekend_post.settings_updated` there, with the number of stored home venues
(`home_venues`) as its only detail. Saving its look puts
`games.weekend_post.look_updated` there, with no details, and saving its sample
`games.weekend_post.sample_saved`, with no details either. Uploading a background of the weekend post puts
`games.post.background_set` there, with its `content_type` and `size` as details.

## Deleting a season

Deleting takes away the season with its games, sync dates and run log, for good: there is no undo.
No other season is touched, and the audit log keeps what it has. The number of games that is
stated counts every stored game of the season, also those from before the sync window.

It takes the season's sync lock, without waiting for it, so a season whose sync is running is not
deleted. A sync that reaches the lock after the deletion is refused as for an unknown season,
fetches nothing and leaves no run.

## Sync dates

A new season is planned to sync on its first day and on the first day of its fourth month: 1 July
and 1 October for autumn, 1 January and 1 April for spring. A default that is before today, the
date in `Europe/Stockholm`, is left out. Seasons made before the games module had sync dates have
none until an admin adds them.

An admin may add, change and remove dates, also before the season starts, and may remove them all.
Saving replaces the dates that are `planned` or `failed`; a `failed` date that stays in the list
stays `failed`. A `done` date is left as it is, whether it is given again or not. A new date is
`planned`; only the tick sets another status, see [Scheduled syncs](#scheduled-syncs).

## Scheduled syncs

`skali tick` (`just tick <variant>`) syncs what is planned, as the system, whether the tiles are on
or off. A deployment runs it **once a day**, at 05:00, `Europe/Stockholm`, unless its values say
otherwise (see [Running the tick](../../README.md#running-the-tick)).

A date is due when it is today or past, today being the date in the timezone of the season's
source, and it is `planned` or `failed`. A season with due dates is synced once, however many there
are, as by [Sync](#sync), with the trigger `schedule`, no user and never confirmed:

| The sync | The due dates |
|---|---|
| goes through (`ok`) | `done`, linked to the run |
| is `failed`, or `stopped` by the guard | `failed`, linked to the run, and due again at the next tick |
| leaves no run: the season has no source, another sync of it is running, or the database refuses | stay as they are, and are due again at the next tick |

The dates are settled in the transaction of the run, so a date is never `done` without a sync. Only
the dates that were due when the season's sync began are settled: one an admin adds during the
fetch stays `planned`, and one removed during it is not brought back.

A stopped season is therefore tried every day until someone syncs it with the confirmation; the
tick after that marks its dates `done`. A confirmed sync by hand does not settle them itself.

**A season that is over** is not given up. From 30 days after its last day the window is empty, so
a feed that can be had gives an `ok` run that changes nothing, and the dates become `done`. A
calendar that can no longer be had gives a `failed` run every day, until an admin removes the
`failed` date or deletes the season.

The exit code is zero also when a sync failed or stopped, which the run log records, and when a
season was passed over for want of a source or because its sync was running, which is logged. It
is non-zero when the tick cannot start (no database, or one not migrated) and when the database
refuses a season's sync or the seasons cannot be read, after the other seasons have had their
turn. Whoever runs the tick learns of failed syncs from the sync page, not from the exit code.

## Sources

A season's games come from one source, chosen by kind. `svenskalag` is the only kind.

| Setting | Means |
|---|---|
| `url` | the calendar address. `webcal://` is stored as `https://`; any other scheme is refused |
| `team_suffix` | what the source adds to a team's name |
| `cup_words` | plain words that mark a game as a cup game, to be found in its title ignoring case; a comma parts two words |
| `timezone` | the timezone of the calendar's local times, `Europe/Stockholm` unless set |

The address can carry a private key. It is not put in the audit log, in logs or in error
messages, and the commands do not print it. The settings form shows it, to those with
`games.configure`. The sync page is not given it, by anyone's login: it says only that a calendar
is set.

### Reading a Svenskalag calendar

These rules turn the events of a feed into games. They rest on assumptions about the feed that
are checked against a real one by hand.

| Of a game | Comes from |
|---|---|
| kind | `cup` when the title contains a cup word, ignoring case; else `match` when the title starts with `Match`. Other events are not games |
| team | the text after the last `//` in the title, without the team suffix at its end, nor a hyphen that joined them when the suffix is entered without it. An event without a team is skipped |
| title | the text before that `//` |
| home, away, series | a title `Match: A - B (series)` |
| status | `cancelled` for `STATUS:CANCELLED`, else `scheduled` |
| start, end | times ending in `Z` are UTC, all others are in the source's timezone, whatever zone they name. `VALUE=DATE` is all day. A missing end, or one before the start, is an hour after the start, or a day for an all-day event |
| gathering | `Samling: kl HH:MM` or `Samling: <place>, kl HH:MM` in the first line of the description, on the day of the game; else the start |
| venue | the location |
| reference | the uid |

A game is kept when the day it starts is in the window: from the later of the season's start
and 30 days before today, to the season's end. Skipped, and said so, are games without a
readable start, a uid or a team, and games with the uid of an earlier one. A local time that
the clock skips is read an hour later, and one that occurs twice as the first of the two.
Links are left out of titles and venues, as the feed can hold its own address. Descriptions
are not printed. A feed that is cut off or not UTF-8 is refused.

## Fetching

A sync without a saved file fetches the season's address:

- over `https` only, also after a redirect, with at most 5 redirects and no `Referer`;
- within 60 seconds for the whole fetch, the answer's body included;
- with `User-Agent: skali-games/<version>`;
- reading at most 20 MB, counted as it arrives. Nothing is asked for compressed, and nothing is
  unpacked.

Only a 2xx answer is taken. Anything else, and an answer that is not a whole calendar, such as a
login page, is a `failed` run that changes nothing. Why a fetch failed is said in fixed words,
such as `could not connect to the calendar server`: no run, answer, log line, audit entry or
command output holds the address or a redirect's target. The server's certificate is checked
against the root certificates built into the program. An address on the internal network is
fetched like any other, so only admins set addresses.

## Sync

A sync reads the feed of a season and brings the stored games up to date in one transaction,
together with the run that records it. A game is known by the uid of its event.

| The feed, against the stored games | The sync |
|---|---|
| a uid that is not stored | adds the game |
| a stored uid with other values, such as a new time | updates the game, which keeps its id. This also holds for a game stored from before the window whose uid turns up inside it |
| a stored game that is now `STATUS:CANCELLED` | marks it `cancelled`, and counts it as cancelled rather than updated |
| no game for a stored one in the window: its event is gone, has moved out of the window or is no longer taken as a game by its title | deletes it |
| an event of a stored game that is skipped (no readable start or team) | leaves the stored game as it is |

Stored games from before the window are not deleted. A sync that would delete more than half of
the games stored on the days of the window changes nothing and is logged as `stopped`, with the
counts of what it would have done, unless it is confirmed. A feed without any game is such a
case whenever a game is stored there. A feed that cannot be had or parsed, and a write that
fails, change nothing and are logged as `failed`.

One sync of a season runs at a time: a second one is refused with "a sync is already running" and
leaves no run. Other seasons are not held up.

The lock holds a database connection, in an open transaction, for as long as the fetch lasts. A
sync started on the page runs to its end also when the page is closed: it is logged and audited,
and the page does not show it afterwards. If the program is stopped during a sync, no game has
changed and there is no run.

A new uid for the same game, should the source give one, is a deletion and an addition: the game
gets a new id. Whether Svenskalag keeps the uid of a moved game, and how it marks a cancelled
one, has not been seen in a real feed.

## API

Under `/api/modules/games`. Refusals are 400, 401, 403, 404 or 409 with `{"reason": "..."}`.

| Route | Permission | Answers |
|---|---|---|
| `GET /games?season=&team=&from=&to=&status=` | `games.read` | `200 {"games": [...]}`, see [Reading games](#reading-games) |
| `GET /seasons` | `games.read` | `200 {"seasons": [{"id", "name", "starts_on", "ends_on"}]}`, the latest first; nothing about source or sync |
| `GET /weekend-post/weekend` | `games.post` | `200 {"saturday", "sunday"}`, the days of next weekend: from Monday to Friday the coming one, on Saturday and Sunday the current one. The days are told in the timezone of the season that covers today (the date in Sweden), and in `Europe/Stockholm` when none does |
| `GET /weekend-post` | `games.post` | `200 {"saturday", "sunday", "days", "left_out", "venues_set"}`, see [Rows of the post](#rows-of-the-post) |
| `POST /weekend-post/render` with `{"rows": ["123", "130+131"]}` | `games.post` | `200 {"text", "png_base64", "picture_refused"}`: the post text of those rows of next weekend, see [Post text](#post-text), and the picture of them, see [Post picture](#post-picture), which may be missing while the text is not; `409 {"reason": "rows_changed"}` when an id is not among its rows, as after a sync; `400 {"reason": "rows_invalid"}` when not of this shape |
| `GET /admin/weekend-post/settings` | `games.configure` | `200 {"home_venues": [...], "post_template", "line_template", "day_template"}`; until saved, the venues are empty and the templates the defaults |
| `PUT /admin/weekend-post/settings` with any of those fields | `games.configure` | `200` with the settings as stored; a field that is left out stays as it was. Spaces around a venue's name are removed, and blank names and repeats (ignoring case and extra spaces) are dropped. `400 {"reason": "post_placeholder_unknown"}`, `"line_placeholder_unknown"` or `"day_placeholder_unknown"` for a template with a placeholder it does not have, and nothing is saved; `400 {"reason": "settings_invalid"}` when not of this shape |
| `GET /admin/weekend-post/look` | `games.configure` | `200` with the fields of [the look](#the-look); until saved, the defaults |
| `PUT /admin/weekend-post/look` with those fields | `games.configure` | `200` with the look as stored. The whole look is replaced: a field that is left out gets its default. `400 {"reason"}` for a value that is refused, see [the look](#the-look), and nothing is saved; `400 {"reason": "look_invalid"}` when not of this shape |
| `POST /admin/weekend-post/preview` with those fields and `games` | `games.configure` | `200 {"png_base64", "picture_refused"}`: a PNG in base64 of that look, saved or not, with `games` made-up games (a whole number from 1 to 12, `5` when left out; `400 {"reason": "games_out_of_range"}` for another number) on the stored background, and `picture_refused` as for [the post picture](#post-picture). It stores nothing. Refuses a look as `PUT` does |
| `POST /admin/weekend-post/sample` | `games.configure` | `204`: draws the saved look with 5 made-up games on the stored background and keeps the PNG as the sample, in the place of the one there was. `409 {"reason": "no_background"}`, `"too_many_games_for_area"` or `"render_failed"` when there is no picture, and the sample stays as it was |
| `GET /weekend-post/sample` | `games.post` | the sample, a PNG, with `Cache-Control: no-cache` and `X-Content-Type-Options: nosniff`; `404 {"reason": "not_found"}` before any sample is saved |
| `GET /admin/weekend-post/venues` | `games.configure` | `200 {"venues": [{"venue", "count"}]}`: the venues of the stored games from today (the date in Sweden) to 56 days ahead, of every status, the most used first. A game without a venue is not counted |
| `GET /sync/seasons` | `games.sync` | `200 {"seasons": [{"id", "name", "starts_on", "ends_on", "source_set"}], "is_admin"}`, the latest first; `is_admin` says whether the caller is an admin |
| `GET /sync/seasons/{id}` | `games.runs.read` | `200 {"id", "name", "starts_on", "ends_on", "source", "sync_dates", "runs"}`; `404 {"reason": "season_unknown"}`. `source` is `null` or `{"kind", "team_suffix", "cup_words", "timezone"}`, without the calendar address; `sync_dates` is `[{"date", "status"}]`, the earliest first, with `run_id` on a date the tick has synced for; `runs` are the last ten, the latest first, see [Runs](#runs) |
| `POST /sync/seasons/{id}` with `{"confirm": false}` | `games.sync` | fetches and syncs the season: `200` with the run, whether its `result` is `ok`, `failed` or `stopped`; `409 {"reason": "sync_running"}`; `400 {"reason": "no_source"}`; `404 {"reason": "season_unknown"}`, also when the season is deleted as the sync starts. `confirm` lets it delete more than half. The run is as in [Runs](#runs); the counts of a `stopped` run are of what it did not do |
| `GET /admin/seasons` | `games.configure` | `200 {"seasons": [{"id", "name", "half", "year", "starts_on", "ends_on", "source", "sync_dates", "games"}]}`, the latest first; `source` is `null` or `{"kind", "url", "team_suffix", "cup_words", "timezone"}`; `sync_dates` is as above; `games` is the number of stored games |
| `GET /admin/seasons/defaults?half=&year=` | `games.configure` | `200 {"name", "starts_on", "ends_on"}`, the name being `VT-<yy>` or `HT-<yy>`; `400 {"reason": "year_invalid"}` |
| `POST /admin/seasons` with `{"half", "year", "name"}` | `games.configure` | `201` with the season; `400 {"reason": "name_empty"}` or `"year_invalid"` (outside 2000 to 2099); `409 {"reason": "name_taken"}`. Spaces around the name are removed |
| `DELETE /admin/seasons/{id}` | `games.configure` | `204`; `404 {"reason": "season_unknown"}`; `409 {"reason": "sync_running"}`, see [Deleting a season](#deleting-a-season) |
| `PUT /admin/seasons/{id}/source` with `{"kind": "svenskalag", "url", "team_suffix", "cup_words", "timezone"}` | `games.configure` | `200` with the season; `400 {"reason": "url_not_https"}`, `"timezone_unknown"` or `"source_invalid"` (not of this shape); `404 {"reason": "season_unknown"}`. Settings left out are empty, the timezone the default |
| `PUT /admin/seasons/{id}/dates` with `{"dates": ["2027-07-01", ...]}` | `games.configure` | `200` with the season; `400 {"reason": "date_twice"}` or `"date_invalid"` (not a date, or outside 2000 to 2099); `404 {"reason": "season_unknown"}` |
| `POST /admin/weekend-post/background` with the picture as the body | `games.configure` | `204`; the picture takes the place of the background there was. PNG, JPEG or WebP, told by its first bytes: `415 {"reason": "unsupported_image"}` for anything else, SVG too; `413 {"reason": "image_too_large"}` over 5 MB |
| `GET /admin/weekend-post/background` | `games.configure` | the stored picture, with `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`; `404` before any upload |

### Rows of the post

`GET /weekend-post` answers the home games of next weekend: the stored games of its Saturday and
Sunday whose venue contains one of the home venues, made into rows as by
[post render](#post-render). `days` is `[{"date", "rows"}]`, only days with a row, and a row is
`{"id", "starts_at", "venue", "opponent", "chips", "series"}`: `id` is the game's number, or
`<id>+<id>` for an internal game, `chips` are our team or teams, and `opponent` and `series` can
be `null`. `left_out` is `{"cancelled", "all_day"}`, the home games that are not among the rows.
`venues_set` is `false` while no home venue is saved; no game is then a home game.

### Post text

The text is made from three templates, saved on the Weekend post tab. A `{name}` in one is replaced
by:

| Template | Placeholders | Default |
|---|---|---|
| post | `{days}`: each day's heading and game lines, a blank line between days | `🏀 Helgens hemmamatcher! 🏀`, `{days}`, `Kom och heja! 📣`, a blank line between |
| game line | `{time}`, `{home}`, `{away}`, `{team}`, `{opponent}`, `{venue}`, `{series}`; `{home}` is our team and `{away}` whom it meets, as drawn | `{time} {home} – {away}` |
| day heading, also used in the picture | `{weekday}`, `{Weekday}`, `{day}`, `{month}`, `{monthnum}` | `{Weekday} {day} {month}` |

The names of weekdays and months are Swedish on the page and the route.

### Post picture

`png_base64` is a PNG of the rows, drawn on the stored background and of its size, in base64. The
day headings are made with the stored day heading template, and the look is [the saved one](#the-look).

The text of the post comes back even when the picture cannot be drawn: `png_base64` is then
`null` and `picture_refused` says why, and with a picture `picture_refused` is `null`. The cause of
`render_failed` is logged.

| `picture_refused` | why | the page says |
| --- | --- | --- |
| `no_background` | no background is stored | No background uploaded yet |
| `too_many_games_for_area` | the list does not fit even at the smallest font size | Too many games for the area: untick some or make the area bigger |
| `render_failed` | the stored background cannot be decoded, or drawing failed otherwise | The picture could not be drawn |

### The look

One look, set on the Weekend post tab, is used for the picture on the page and, for the options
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

### Runs

The routes answer a run as `{"id", "trigger", "started_at", "finished_at", "result", "added",
"updated", "cancelled", "deleted", "error"}`, the times with their offset, in the timezone of the
season's source. They do not say who started it: the run log keeps the user's id, and only the
command `games runs` prints it. A run stays when that account is deleted.

### Reading games

`GET /games` is what other tiles and pages build on. It answers the stored games that match every
filter given, in time order (start, then team). Every filter is optional, and an empty one is not
given.

| Filter | Lists |
|---|---|
| `season` | the games of the season with that name, written exactly; `404 {"reason": "season_unknown"}` when there is none |
| `team` | the games of the team with that name, ignoring case. A team is only known by its games, so one without games gives an empty list |
| `from`, `to` | the games that are on a day of the period, written `2027-08-31`. Both days are included. A day is a date in the timezone of the game's season. A game is on every day from its start to its end (an end at midnight belongs to the day before), so `from` today lists a game that has started today, also when it is over, and one that lasts until today or longer. A `from` after `to` is not refused |
| `status` | `scheduled` or `cancelled` |

An unreadable day, or a year outside 1 to 9999, is `400 {"reason": "date_invalid"}`, another
status `400 {"reason": "status_invalid"}`, and a filter given twice
`400 {"reason": "query_invalid"}`. Unknown parameters are ignored.

A game has these fields and no others:

| Field | Is |
|---|---|
| `id` | the game's number, which stays while the source's uid does |
| `season_id` | the `id` of its season in `GET /seasons` |
| `kind` | `match` or `cup` |
| `status` | `scheduled` or `cancelled` |
| `team` | the club's team |
| `home`, `away`, `series` | text, or `null` when the source does not say |
| `title` | the title as the source has it |
| `starts_at`, `ends_at`, `gathers_at` | times with their offset, in the timezone of the season's source, such as `2027-08-16T10:00:00+02:00` |
| `all_day` | `true` for a game of whole days; `ends_at` is then the midnight after its last day |
| `venue` | the place, possibly empty |

## Commands

`just run <variant> games ...`, or `skali games ...`. They call the same functions as the routes,
as the user given with `--as <email>`, and need an active account with the permission.

| Command | Permission | Does |
|---|---|---|
| `games seasons list [--json]` | `games.configure` | prints the seasons with their dates, the latest first |
| `games seasons add --half spring\|autumn --year <year> [--name <name>] [--json]` | `games.configure` | creates a season, named `VT-<yy>` or `HT-<yy>` unless `--name` says otherwise, and prints it |
| `games seasons remove <name> [--yes] [--json]` | `games.configure` | deletes the season of that name, see [Deleting a season](#deleting-a-season). Without `--yes` it deletes nothing, says on stderr how many games would go and how to go on, and exits non-zero. With `--yes` it prints the name and the number of games that went, or `{"id", "name", "games"}` with `--json` |
| `games seasons set-source <name> --url <url> [--team-suffix <text>] [--cup-word <word>]... [--timezone <zone>] [--json]` | `games.configure` | sets the Svenskalag settings of the season with that name, replacing those it had, with the refusals of the route |
| `games seasons set-dates <name> [<date>]... [--none] [--json]` | `games.configure` | replaces the sync dates of the season with that name, as the route does. Removing them all takes `--none`, which cannot be combined with dates; without dates and without `--none` it is refused |
| `games sync <name> [--file <path>] [--confirm] [--dry-run] [--json]` | `games.sync` | fetches the season's calendar and syncs it, or reads it from a saved file with `--file`. Prints the counts, or the run with `--json`; a `stopped` or `failed` run is said on stderr with a non-zero exit. `--confirm` lets it delete more than half |
| `games sync <name> [--file <path>] --dry-run` | `games.sync` | prints what the sync would add, update, cancel and delete, whether it would stop, the games it skipped, and the titles it did not take as games, each with a count, of the events in the sync window or without a readable start. It writes nothing, no run and no audit entry either |
| `games games <name> [--team <team>] [--json]` | `games.read` | prints the stored games of the season, the earliest first; `--team` ignores case |
| `games runs <name> [--json]` | `games.runs.read` | prints the log of the season's syncs, the latest first, each with the display name of the user who started it (`a deleted account` when that account is deleted; `--json` gives the user's id) |
| `games post render --out <path> [options]` | `games.configure` | draws the home games of a weekend on the background and prints the post text, see [post render](#post-render) |

With `--json`, a dry run prints `{"season", "from", "to", "added", "updated", "cancelled",
"deleted", "would_stop", "skipped", "other_events", "unrecognised", "outside_window"}`,
`would_stop` being `null` or why, `unrecognised` `[{"title", "count"}]` and `other_events` the sum of those counts. `games` prints
`{"games": [...]}` and `runs` `{"runs": [...]}`.

`--json` gives JSON on stdout. A refused or failed command says why on stderr and exits non-zero.

### post render

Draws the weekend post. It reads the stored games of the weekend and stores nothing.

```
just run demo games post render --as ann@club.example \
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
| `--venues <names>` | the home venues, comma-separated. A game is a home game when its venue contains one of them, ignoring case and extra spaces | those saved on the Weekend post tab; with none saved, no game is a home game |
| `--weekend <date>` | any date of the weekend: a weekday gives the coming one, a Saturday or Sunday its own | the next weekend, as for the tile `weekend-post` |
| `--games <path>` | the games of this file, as `games games <name> --json` prints them, instead of the stored ones; only those starting that weekend are drawn | the stored games of every season |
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
| `--language sv\|en` | the language of the weekday and month names | `sv` |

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
just run demo games post render --as ann@club.example \
  --out post.png --auto-adjust
```

#### What is drawn

- Cancelled and all-day games are left out.
- The two entries of an internal game are one row with two chips. They are two home games of
  different teams with the same start and venue; `home` and `away` are not compared, as the two
  entries can name the teams differently. This assumes that a home venue has one game at a time.
- The opponent is the side of `home` and `away` named in fewer of the weekend's games, since our
  own club is in all of them; `away` when both are named as often.
- The text is as large as fits the area. A list that does not fit at the smallest size is refused:
  "too many games for the area: untick some or make the area bigger".
- A weekend without home games, an unknown placeholder, a bad colour, area (of either kind), font, panel opacity,
  opponent weight, row spacing, heading size or date weight is refused, with a non-zero exit, and
  nothing is written.

## Jobs

One, run by `skali tick`: [Scheduled syncs](#scheduled-syncs).

## Settings

None.

## Pages

In `frontend/` (ADR 0014).

| Route | Tile | Page |
|---|---|---|
| `/games` | `games` | the games from today on, the day of the reader's device, grouped by the day they start and filtered by team among those listed: time, teams or title, team, cup, gathering time, venue and series, with a cancelled game struck through and marked "Cancelled". Says so when there are none. Reads `GET /games` only |
| `/games/weekend-post` | `weekend-post` | the Saturday and Sunday of next weekend. Before **Generate**, the sample picture saved by an admin, or "No sample yet". **Generate** lists its home games by day, each with a checkbox, all ticked, and says how many were left out. Below them is the post text of the ticked games, in a box to edit, with **Copy**; it is written anew when a tick changes, and edits are not saved. Below it is the [picture](#post-picture) of the ticked games with **Download PNG**, drawn anew when a tick changes; without a background the page says that an admin needs to upload one, and when the list does not fit the area or the picture cannot be drawn the page says so in its place. The text and **Copy** are there in every case. When a listed game is no longer among the weekend's, the list is read again and the page says so. Says so when there is no home game at our venues, and when no home venue is set yet. Calls `/weekend-post...` only |
| `/games/sync` | `games-sync` | every season with a **Sync now** button, off while its sync runs and for a season without a source. Shows the counts, or why it failed; after a `stopped` run it asks, with the number of games that would be deleted, and on yes syncs again with `confirm`. The calendar is then fetched anew, so the number deleted can differ. Under each season, to read only: the last ten runs with time, what started it (Sync now, the command or a planned date), result, counts and error; the sync dates with their status; and the source settings, with "Calendar: set" for the address. The runs are read again after each sync, also one that was refused or not answered. Admins get a link to `/games/admin`. Calls `/sync/...` only |
| `/games/admin` | `games-admin` | two tabs. "Weekend post" uploads the background, refusing in words a file that is no PNG, WebP or JPEG or is over 5 MB, and shows the stored one. Below it is the look: the switch **Adjust to the number of games**, then the list area as four numbers, the font, the colours, the team prefixes, the weights, the heading size, the row spacing and the panel behind the list. With the switch on, the list area, the weights, the heading size and the row spacing are hidden and a hint says what background [the standard layout](#the-standard-layout) needs. Above the look is a preview with 1 to 12 made-up games, as chosen, that outlines the list area (with the switch on, both standard areas), warns when the switch is on and the background is not square, and is drawn anew shortly after a change, saved or not; **Save look** stores it, and a refused value is said at its field. **Save as sample** draws the saved look with 5 made-up games and keeps it as the sample of the `weekend-post` page, saying why when there is no picture. Then come the three templates of the post text, with their placeholders, and why one is refused; then the home venues, one a line, and below them the venues of the games of the next 8 weeks with their counts. "Seasons" has the seasons with their dates, the source settings of each on a tab per source kind and its sync dates, a **Delete season** button that first asks, with the season's name and its number of stored games as of then, and a form for a new one: half and year give the dates and pre-fill the name; shows why a season is refused |

## MCP

Three read-only tools, all taking `games.read`. An anonymous caller has them only when `games` is
granted to the public. None gives an id.

| Tool | Arguments | Gives |
|---|---|---|
| `list_games` | all optional: `team` (ignores case), `from` and `to` (days as `2027-08-31`), `status` (`scheduled` or `cancelled`), `season` (a season's name), `limit` (50 without it, from 1 to 200; a value outside that is refused) | the games, the earliest first, each with `season` (its name), `team`, `kind`, `title`, `home`, `away`, `series`, `venue`, `starts_at`, `ends_at`, `all_day`, `gathers_at` and `status`; times are ISO 8601 in the timezone of the season's source |
| `list_seasons` | none | the seasons, the latest first, each with `name`, `starts_on`, `ends_on` and `teams`: the names of the teams with games in it, each once, sorted |
| `list_weekend_home_games` | optional: `weekend` (a date as `2027-02-06`: the weekend of that date, a weekday giving the coming one; without it next weekend, the one of the [weekend post](#rows-of-the-post); anything else is refused) | the home games of the weekend: `saturday`, `sunday` and `days`, only those with a game, Saturday first, each with `date` and `games`, the earliest first, each with `starts_at`, `ends_at`, `venue`, `teams`, `opponent`, `series`, `status` and `all_day`; `ends_at`, `opponent` and `series` may be `null`, and times are as in `list_games`. When no home venues are saved it is an error that points to the Weekend post tab, not an empty list |

`list_weekend_home_games` finds home games as the weekend post does: the venue contains a saved
home venue, ignoring case and extra spaces, and the two entries of an internal game are one game
with two `teams` and no `opponent`, unless one entry alone is cancelled. Unlike the post, it has the
cancelled and all-day games too; an all-day entry, such as a cup two of our teams play in, is one
entry per team.

`list_games` without `season` and `from` starts today (in Sweden); with `season` and no `from`, at
the season's first day. Cancelled games are included unless `status` asks otherwise. `limit` cuts
the list after the filters.
