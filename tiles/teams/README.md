# Module: teams

A club's teams, who coaches them and when they practise, read from its Svenskalag website.

So far the module has a page with the teams, their coaches and weekly practices; on the Teams tab
of `teams-admin` the list of every team, where an admin removes what is no team and adds, renames and deletes
the teams the website does not have, coaches and practices of any team, and the user
of each coach; on its Lead teams tab the teams a user leads; on its Svenskalag
tab the settings of that source and **Sync now**; a team that leaves the list is delisted until
an admin decides; and the command that does the same
sync: it imports the teams on the club's team list with the coaches and weekly practices on each
team's page. An LLM lists the teams over [MCP](#mcp).

## Tiles

| Id | Title | Icon | Page | Who gets it by default |
|---|---|---|---|---|
| `teams` | Teams | `users` | `/teams` | admins only, until an admin grants it; it may be granted to the public |
| `teams-admin` | Teams settings | `users-round` | `/teams/admin` | admins only; hidden |

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `teams.read` | see the teams with their coaches and practices, on the page and over MCP | public | `teams` |
| `teams.configure` | see every team, remove and restore one, keep a delisted one; add, change and delete a manual one, and coaches and practices added by hand; see the names of all users, link a coach to one and set the teams a user leads; read and save the settings of the source, and sync | logged in | `teams-admin` |

## Data

Schema `teams`:

| Table | Columns |
|---|---|
| `source` | at most one row: `kind` (`svenskalag`), `address`, `coach_headings`, `other_headings`, `pause_ms`, `updated_at` |
| `team` | `id`, `name`, `origin` (`svenskalag` or `manual`), `source_ref` (the path of the team's page; empty for a manual team; unique), `group_heading`, `status` (`active`, `delisted` or `removed`), `position` (the place in the team list; 0 for a manual team) |
| `run` | the last 20 syncs: `id`, `started`, `ended`, `started_by` (the user's id only), `status` (`running`, `done`, `done_with_errors`, `failed` or `interrupted`), `added`, `updated`, `delisted`, `returned`, `errors`; and for progress `fetched` (team pages gone through), `queue_left` and `current_page` |
| `coach` | `team_id`, `name` (empty for a coach [made of a user](#a-coachs-user)), `role` (the heading they stand under), `origin` (`svenskalag` or `manual`), `position`, `user_id` (the user the coach is [linked](#a-coachs-user) to; empty for none), `unlinked` (the link was taken away by hand) |
| `practice` | `team_id`, `weekday` (1 is Monday, 7 is Sunday), `starts_at`, `ends_at`, `venue` and `note` (empty when there is none), `origin` (`svenskalag` or `manual`), `position` |
| `run_team` | `run_id`, `team_id` and `kind`: the teams a run added or updated (`added`, `updated`), delisted or found back on the list (`delisted`, `returned`), found without coaches (`without_coaches`), or removed the coaches or practices of (`lost_coaches`, `lost_practices`) |
| `run_unlinked` | the coaches a run could not link: `run_id`, `team_id`, `position`, `name` and `several` (whether several users have the name, or none) |
| `unread_line` | the lines of a team's page that a run could not read: `run_id`, `team_id`, `position`, `line` |

`team` also has `last_read`, when the team's page was last read.

A team is known by the path of its page: its `id` stays when its name changes. A changed path is
one team delisted and another added.

Saving the source puts `teams.source.updated` in skali's audit log, without details. A sync, started
with **Sync now** or with the command, puts `teams.sync.started` there before it sets out, with the
run's id, whatever comes of it. It holds no name; how the run ended is on its record. A dry run
puts nothing there. Removing a team puts `teams.team.removed` there, and restoring it
`teams.team.restored`, keeping a delisted one `teams.team.kept`, with the team's id and nothing
else; adding, changing and deleting a manual
team put `teams.team.added`, `teams.team.changed` and `teams.team.deleted` there the same way. A
coach added, changed or deleted by hand puts `teams.coach.added`, `teams.coach.changed` or
`teams.coach.deleted` there, and a practice `teams.practice.*`, with the entry's id and the team's
and nothing else: no name, and nothing of what was written. Linking a coach to a user puts
`teams.coach.linked` there the same way, also after **Register as new user**, and taking the link
away `teams.coach.unlinked`. A link that a sync makes and the **Lead teams** tab's changes are
audited the same way.

**Added by hand.** A coach or practice with `origin` `manual` is written by an admin, on any team,
crawled or manual. A sync never touches it. It stays with a crawled team that is removed and
restored, and goes with a manual team that is deleted. A crawled entry cannot be changed here: it is
corrected on Svenskalag. A coach's role and a practice's hall and note may be empty.

**Personal data.** A coach's name is personal data that is not tied to an account: deleting an
account (ADR 0016) does not remove it: it removes the links to that account. The name goes when the team page no longer has it, or by hand.
An unread line is the page's own text, so it can name a person, and so is the name of a coach that
a run could not link; both go with their run, after 20 syncs. Phone numbers, email addresses and players are not stored, printed or logged: contact
details are taken out of what is read, the news and the squad page are never read, and the pages are
read without logging.

## A coach's user

A coach may be linked to a user of skali (ADR 0037), and one user to several coaches. `teams`
stores the user's id as the link, never an email address. A link gives no rights: what a leader may
do is decided by grants. A name never makes an account; only **Register as new user** does.

**By hand.** On the Teams tab an admin picks a user in a field that lists the users as the name is
typed, each with their status and the date they were added, or presses **Register as new user**,
which makes a registered user with the coach's name and links it. Only an administrator of skali
can register; the button is not there for others. When a user, with an account or without, already
has the coach's name (capitals and extra spaces do not matter), **Register as new user** first warns
and names them, and the admin picks one of them or presses **Register a new user anyway** for a
different person with the same name. A team with a coach without a user is marked, unless it is
removed.

**A coach's name.** A linked coach who was a name first, from the team's page or written by hand,
keeps that name, also when a user is picked for it later. A coach made of a user, by picking one for
a new coach or by ticking a team, has no name of its own: skali stores the user's id alone, and
every place shows the name the user has now (ADR 0016).

**A new coach.** The name field of a coach added or changed by hand lists the users the same way.
A picked user is linked. A new coach is then made of that user; a changed one keeps the name it has
of its own, if any. A name that is not picked is kept as a name only, so writing one over the name
of a coach made of a user takes the link away.

**Lead teams.** On the tab of that name an admin picks a user and ticks the active teams they lead.
A ticked team links a coach there who has the user's name and no user, or else gets a coach added by
hand that is made of the user, with no role. Unticking takes the user's link away: a coach made of
the user is deleted from the team, and one with a name of its own stays, unlinked. So does **Remove
link** on the Teams tab, which is not offered for a coach made of a user: **Delete** takes it away. Teams that are delisted or
removed are left as they are.

**By a sync.** Each sync tries the coaches from the pages of the active teams that have no user and
were not unlinked by hand. It links one only when exactly one active user (registered, invited or
active; not disabled or deleted) has the name, whatever the capitals and extra spaces. With none or
with several it links none, and the run's result and the dry run name them. An account made or
renamed later is so linked at the next sync. A coach added by hand is linked by hand only.

A link or unlink made by hand always stands: no sync changes a link, and one taken away is not made
again. A link, or that it was taken away, stays while the coach's name is on the team's page,
whatever heading it is under; capitals and extra spaces do not matter. A coach who leaves the page
and comes back starts over. A manual coach keeps the link, also when changed.

**Deleting a user** (ADR 0016) takes their links away. A coach made of the user is deleted with
them. One with a name of its own stays under that name, which goes as described under
[Data](#data). Renaming a user renames the coaches made of them and no other.

## What other modules get

`teams` offers [`teams.roster`](../../docs/adr/0036-a-module-depends-on-another.md) to modules that
need it, today `calendar`; its types are in [`api/`](api/src/lib.rs). It gives the active teams,
manual ones included, in the [order of the teams](#order-of-the-teams): each with `id`, `name`,
`group` and `coaches`, each coach with their name and the id of the linked user, if any. The name is empty for a coach who
has [none of their own](#a-coachs-user): the module that asks shows the user's, and never stores it.
It checks no
permission: the module that asks decides who sees what it got.

## API

Under `/api/modules/teams`. Refusals are `{"reason": "..."}`.

| Route | Permission | Answers |
|---|---|---|
| `GET /teams` | `teams.read` | `200 {"teams": ...}`, the active teams in the [order of the teams](#order-of-the-teams), each with `name`, `group` (empty when there is none), `coaches` (`name`, `role`) and `practices` (`weekday` such as `monday`, `starts_at`, `ends_at`, `venue`, `note`), from Monday to Sunday and by time, manual ones among the crawled; manual coaches come after the crawled ones. Delisted and removed teams are not in it, and nothing says whether an entry is crawled or manual |
| `GET /admin/teams` | `teams.configure` | `200 {"teams": ...}`, every team in the same order, removed ones too: each as in `GET /teams`, with `id`, `status` and `manual`, and each coach and practice with `id` and `manual`, and each coach with `user` (`id`, `name`, `status`, `added`, or null), and `from_user: true` for one made of a user, whose `name` is the user's. A sync gives a crawled entry a new `id` |
| `POST /admin/teams` | `teams.configure` | takes `name` and the optional `group`; `201 {"id": ...}`, a manual team; `400` with a reason |
| `PUT /admin/teams/{id}` | `teams.configure` | the same body, a `group` left out being empty; `204`; `400`, `404` or `409` with a reason |
| `DELETE /admin/teams/{id}` | `teams.configure` | `204`, and a crawled team is `removed`, a manual one deleted for good; `404` with a reason |
| `POST /admin/teams/{id}/restore` | `teams.configure` | `204`, and the team is `active`; `404` or `409` with a reason |
| `POST /admin/teams/{id}/keep` | `teams.configure` | `204`, and a delisted team is a manual one; `404` or `409` with a reason |
| `POST /admin/teams/{id}/coaches` | `teams.configure` | takes `name`, the optional `role` and the optional `user`, an id to link, whose name is then shown and `name` is not stored; `201 {"id": ...}`; `400` with a reason; `404` for no team; `409` for a removed one |
| `POST /admin/teams/{id}/practices` | `teams.configure` | takes `weekday` such as `monday`, `starts_at` and `ends_at` such as `17:00`, and the optional `venue` and `note`; the same answers |
| `PUT /admin/teams/{id}/coaches/{coach}`, `.../practices/{practice}` | `teams.configure` | the same bodies; `204`; `400`, `404` or `409` with a reason. With a `user` the coach's stored name stays as it is; without one, a coach made of a user becomes `name` alone, unlinked |
| `DELETE /admin/teams/{id}/coaches/{coach}`, `.../practices/{practice}` | `teams.configure` | `204`, and the manual entry is gone; `404` or `409` with a reason |
| `GET /admin/users?like=<name>` | `teams.configure` | `200 {"users": ..., "can_register": ...}`, every account that is not deleted with `id`, `name`, `status`, `added` (when the account was made) and `same_name` (whether its name is `like`, whatever the capitals and extra spaces), those whose name has `like` in it first; `can_register` is whether the caller is an admin |
| `PUT /admin/teams/{id}/coaches/{coach}/user` | `teams.configure` | takes `user`, an id; `204`; `400` with a reason; `404` with `coach_unknown` |
| `POST /admin/teams/{id}/coaches/{coach}/user` | `teams.configure`, and an admin | registers a user with the coach's name and links it; takes the optional `new_person`; `201 {"id": ...}`, the user's; `403` with `forbidden`; `404` with `coach_unknown`; `409` with `coach_linked`, or with `name_exists` when a user has the name and `new_person` is not true |
| `DELETE /admin/teams/{id}/coaches/{coach}/user` | `teams.configure` | `204`, and the coach has no user, or is gone if it was made of one; `404` with `coach_unknown` |
| `PUT /admin/users/{user}/teams` | `teams.configure` | takes `teams`, the ids of the active teams the user leads, and no other; `204`; `400` with `user_unknown` or `teams_invalid`; `404` with `team_unknown` |
| `GET /admin/source` | `teams.configure` | `200 {"source": ..., "defaults": ..., "crawled_teams": <n>}`; `source` is null until one is saved, `defaults` is what the form starts from, `crawled_teams` counts the active crawled teams |
| `PUT /admin/source` | `teams.configure` | takes the source and the optional `confirmed`; `200` with the source as saved; `400` with a reason; `409` with `address_elsewhere` and `crawled_teams` for an address on [another website](#a-changed-address) that is not confirmed |
| `POST /admin/sync` | `teams.configure` | `202 {"run": <id>}` at once, and the sync goes on; `409` while a sync is running; `400` when no source is saved |
| `GET /admin/runs` | `teams.configure` | `200 {"now": ..., "runs": ...}`, the last 20 syncs, the latest first, and the server's time |

A run has `id`, `started`, `ended`, `started_by`, `started_by_name` (for a deleted account `a deleted account`, in Swedish `ett raderat konto`),
`status`, `added`, `updated`, `delisted`, `returned`, `errors` (the pages that failed, each with its team, or why the run
failed), `teams` (the names now of the teams under `added`, `updated`, `delisted`, `returned`,
`without_coaches`,
`lost_coaches` and `lost_practices`), `not_linked` (`team`, `coach` and `why`: `no_user` or `several_users`), `unread` (`team_id`, `team` and its `lines`, each with the `line` and `practice`: whether it starts
with a weekday) and, while it is running, `progress` (`read` and
`left` team pages, and `current_page`).

| Reason | Means |
|---|---|
| `address_invalid` | the address is not a full `http` or `https` URL |
| `coach_headings_empty` | there is no coach heading |
| `heading_in_both` | a heading is in both lists; case and a colon at the end do not matter |
| `source_invalid` | the body is not a source, such as one with a negative pause |
| `sync_running` | a sync is already running |
| `no_source` | no source is saved |
| `name_empty` | the name of a team or coach is blank |
| `team_invalid` | the body is not a team |
| `team_crawled` | the team is read from the source, and its name and group are corrected there |
| `team_unknown` | there is no team with that id |
| `team_not_removed` | only a removed team can be restored |
| `team_not_delisted` | only a delisted team can be kept |
| `address_elsewhere` | the address is on another website than the saved one, and there are crawled teams |
| `weekday_unknown` | the weekday is none |
| `start_invalid`, `end_invalid` | not a time of day, as hours and minutes |
| `end_not_after_start` | the end is not after the start |
| `team_removed` | nothing is added to a removed team, which nobody sees |
| `entry_crawled` | the coach or practice is read from the source, and is corrected there |
| `coach_unknown`, `practice_unknown` | the team has no coach or practice with that id |
| `coach_invalid`, `practice_invalid` | the body is not a coach or a practice |
| `user_unknown` | there is no account with that id, or it is deleted |
| `coach_linked` | the coach has a user already, so none is registered |
| `name_exists` | a user has the coach's name, so none is registered unless as a `new_person` |
| `link_invalid` | the body has no user id |

## Manual teams

A team that the website does not have is added by hand, with a name and an optional group. Spaces
around them are removed, and several between words become one. It is shown like any other team, and
everyone with access to the `teams` tile sees it, also over MCP. No sync changes or removes it, also
one with the same name as a team on the list. Deleting it cannot be undone.

## Delisted teams

A sync marks an active crawled team that is no longer on the team list as **delisted**. Members and
MCP do not see it; it keeps its coaches and practices, and they can still be added to, changed and
deleted. The admin decides:

- **Remove**: it becomes a removed team. No sync brings it back.
- **Keep as manual team**: the team and its coaches and practices become manual, it is shown again,
  and its tie to the page is cut. A team with the same path is then imported as a new one. This
  cannot be taken back.

A delisted team that is on the list again is active with the same `id` and its manual entries.
Manual and removed teams are never delisted. A restored team is active: if it is still not on the
list, the next sync delists it again.

## A changed address

The list of another website would delist the teams. So while active crawled teams are stored,
saving an address on another website is refused until it is confirmed. The same host with and
without `www.`, over `http` or `https`, and another path on it, are the same website.

## Order of the teams

The teams of the team list keep its order. A manual team whose group is written exactly as one of
the list's stands after the last team of that group. Then come the manual teams with a group of their
own, by group, and last every team under no heading. Manual teams beside each other are ordered by
name.

## Commands

| Command | Permission | Does |
|---|---|---|
| `skali teams sync [--dry-run] [--json] --as <email>` | `teams.configure` | imports the teams on the team list, with their coaches and practices |

A sync prints the numbers of teams added and updated (a team whose name or group changed, or whose
page now gives other coach names; the coaches' order and roles and the practices do not count), and
then a line for each of these:

| Line | Means |
|---|---|
| `delisted: <team> <path>` | it is no longer on the list |
| `back on the list: <team> <path>` | it was delisted and is active again |
| `failed: <team> <path>: <why>` | the team's page could not be read; nothing of the team's coaches and practices changed |
| `had coaches, now none: <team> <path>` | its coaches were removed; the club may use a new heading |
| `had practices, now none: <team> <path>` | its practices were removed |
| `without coaches: <team> <path>` | the page was read and has no coach |
| `unread: <team> <path>: <line>` | a line in a list of coaches that is neither a name nor contact details, or a line that starts with a weekday and cannot be read as a practice |
| `linked: <team> <coach>` | the sync linked the coach to the one user with the name. A dry run prints `would link: <team> <coach>` |
| `not linked: <team> <coach>: no user has the name` or `: several users have the name` | a coach from the page was not linked for this reason |
| `coach without user: <team> <coach>` | a coach of an active team, from the page or added by hand, has no user |

`--dry-run` prints what would change, and stores no team, coach, practice or run: a `would add:` or
`would update:` line for each team that would change; a `would delist: <team> <path>` or
`would bring back: <team> <path>` line in place of the two lines above; for every coach and practice on the pages a
`coach: <team> <path>: <name> (<role>)` or
`practice: <team> <path>: <weekday> <start>-<end>, <hall> (<note>)` line; the lines above; and the
numbers.

`--json` prints the result: `added`, `updated`; `delisted` and `returned` (`name`, `path`); `teams`, each with `change` (`added` or
`updated`), `name`, `group` and `path`; `pages`, each page that was read with `name`, `path`,
`coaches` (`name`, `role`), `practices` (`weekday` such as `monday`, `starts_at`, `ends_at`,
`venue`, `note`) and `unread`; `failed` (`name`, `path`, `why`); `without_coaches`,
`lost_coaches` and `lost_practices` (`name`, `path`); `linked` (`team`, `coach`), `not_linked`
(`team`, `coach`, `why`) and `without_user` (`team`, `coach`), for a dry run as the sync would leave
them. A sync that fails ends the command with a non-zero exit code; one
where only some team pages fail does not.

## Sync

- Each team on the list is stored with its name, the group heading it is listed under and the path
  of its page. A team linked twice is stored once. A second sync updates a new name or group.
- A team is a link in the list of teams of a panel. Links of the site's menu, to profiles, to forms
  and to other websites are not imported.
- A team that is no longer on the list is [delisted](#delisted-teams), and one that is back is
  active again. A dry run only names them.
- A team that an admin has removed stays `removed`: its page is not fetched, and it is counted
  neither as added nor as updated. It keeps the name, group, coaches and practices it had. One that
  is removed while a sync is going keeps its coaches and practices; that sync may still write its
  new name and group.
- If the list cannot be fetched, or has no teams, the sync fails, changes nothing and delists
  nothing.
- Then each team's page is read, and its crawled coaches and practices become those on the page. A
  page that cannot be read changes nothing for that team; the run ends as `done_with_errors`.
- One sync at a time, a dry run included: a second is refused with "a sync is already running". A
  run that was cut off is read as `interrupted`.

**Coaches.** Only the introduction is read: the texts at the top of the main column of the team's
page, never anything in the news. A paragraph, or a part of one between line breaks, is a line.

- A line that is a coach heading of the source starts a list; case and a colon at the end do not
  matter. A name may follow on the same line: `Ledare: Anna Example`. The role is the heading as
  the settings have it.
- A name is 1 to 5 words that each start with an upper-case letter, without digits, and no heading.
  A label such as `Namn:` and contact details are taken off. Several names on a line are split at a
  comma, `och`, `&` or `/`. A line with only contact details is skipped.
- The list ends at a blank line once it has had a coach or contact line, at another heading, at a
  line that starts with a Swedish weekday and has a time range, and at the end of the text block.
- Any other line in a list is unread, and the list goes on. A line that starts with a weekday is
  never a name.
- A name that is twice under one team is stored once, with the first role.

**Practices.** A line of the introduction that starts with a Swedish weekday, singular or plural
(`Måndag`, `Måndagar`), and has a time range is a weekly practice, under whatever heading it stands.

- A time range is two times with a dash between them, spaces or not: `17.00-18.30`,
  `17.00 - 18.30`, `17:00-18:30`. An hour may have one digit, and the dash may be a longer one.
  A `kl.` before the range is left out.
- The hall is the text before or after the time, and may be missing. Text in parentheses is the
  note.
- A line that starts with a weekday and is anything else is unread: no time range, such as
  `17-18.30`; an end that is not after the start; two ranges; another weekday; text on both sides of
  the time outside parentheses.

**Fetching** (ADR 0028). Nothing is fetched but `robots.txt`, the entered address and the pages it
links to as teams, with the pause of the source between requests.

- `robots.txt` is read first and followed. If it cannot be read (any answer but success), nothing
  is fetched. A redirect of it is followed only to `/robots.txt` on the same website.
- A redirect of the list is followed, 5 at most, only on the same website: the same host, with or
  without `www.`, over `http` or `https`. When the list leads to another origin, its `robots.txt`
  is read before the list is asked for there.
- A team's page is asked for at its path on the website where the list was found, if `robots.txt`
  allows it. No redirect of it is followed.

## Jobs

None.

## Settings

One source per deployment. Spaces around the values and blank lines are removed on save.

| Setting | JSON | Default |
|---|---|---|
| Address of the team list: the full URL of the page that lists the teams, such as `https://club.example/our-teams` | `address` | none; no path is assumed |
| Coach headings, one a line | `coach_headings` | `Tränare`, `Assisterande tränare`, `Coacher`, `Ledare` |
| Other headings, one a line: they end a list of coaches, and the people under them are not stored | `other_headings` | `Kontaktperson`, `Administratör`, `Information` |
| Pause between requests, in seconds | `pause_ms` | `1.5` |

A saved source keeps its own headings when the defaults change.

The User-Agent is no setting: it is `skali-crawler/<version> (+<address>)`.

## Pages

In `frontend/` (ADR 0014). Their texts are in `frontend/src/texts/`, in English and Swedish
(ADR 0032); the English ones are quoted below. Team names, people's names, their roles, and the
error of a failed sync are shown as they were written or stored, in either language.

| Route | Tile | Page |
|---|---|---|
| `/teams` | `teams` | the active teams under their group headings, in the [order of the teams](#order-of-the-teams), each with its coaches and weekly practices, or "No coach listed" and "No practice times listed". Teams under no heading stand under "Other teams" when there are groups too |
| `/teams/admin` | `teams-admin` | the Teams tab, the first: the delisted teams, each with **Keep as manual team** and **Remove**, both of which ask first; then every team under its group with coaches and practices, **Remove** for a crawled one and, for a manual one, marked "Added by hand", **Edit** and **Delete**; both ways of taking a team away ask first. **Add team** opens the form for a new one. Each team has **Add coach** and **Add practice**; a coach or practice added by hand is marked, and has **Edit** and **Delete**, which asks first. Each coach shows their [user](#a-coachs-user) with **Change user**, or "No user" with **Link user**, and a team with such a coach is marked "Coach without user". Below them the removed teams, each with **Restore**. The Lead teams tab: a field to pick a user, then a box for each active team under its group and **Save teams**. The Svenskalag tab: **Sync now** with the progress of a running sync, the result of the latest one with the delisted and returned teams, the coaches not linked to a user and the unread lines under their team, each with **Add practice** (a line that starts with a weekday) or **Add coach**, which opens that form of the team beside the line, and the earlier runs; below them the form for the settings, which asks before the address moves to another website. A sync started with the command shows too |

## MCP

One tool, read-only, with `teams.read` (ADR 0020).

| Tool | Arguments | Gives |
|---|---|---|
| `list_teams` | both optional: `team`, teams whose name contains it, and `coach`, teams with a coach whose name contains it; both ignore case, and together they narrow the list | the active teams as `GET /teams` gives them, without the `teams` wrapper: each with `name`, `group`, `coaches` (`name`, `role`) and `practices` (`weekday`, `starts_at`, `ends_at`, `venue`, `note`); no ids |

A team that `coach` finds is given with all its coaches. Practices are the regular weekly times, so
a cancelled practice does not show; the tool's description tells the LLM so.

Login over MCP is not there yet (ADR 0020 §3), so callers over MCP are anonymous: `list_teams` is
there only while `teams` is granted to the public and an admin has turned MCP and anonymous access
on. **That grant also makes the page `/teams` public.** The command line, `skali mcp`, can call the
tool as a user who has the tile.
