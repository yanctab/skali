# skali

skali helps small organizations (clubs, associations, boards, small
companies) get into the LLM age without their own IT department: a panel
of tiles, an admin interface, and the organization's own context served
to any LLM over MCP.

This repo is the generic platform. What is specific to one customer
lives in that customer's own variant repo. See [docs/vision.md](docs/vision.md)
and the decision records in [docs/adr/](docs/adr/).

## Status

An early skeleton. What works today:

- the module contract: a tile is a crate that declares its id, tiles,
  permissions, routes, commands and at most one tick function (`backend/crates/module-api`); skali
  serves the routes under `/api/modules/<id>`, mounts the commands as `skali <id> ...` and checks
  each one's permission;
- `skali tick`, which calls the tick function of every module once, as the system, and ends
  ([ADR 0018](docs/adr/0018-module-commands-and-tick.md)); see [Running the tick](#running-the-tick);
- MCP tools in that contract ([ADR 0020](docs/adr/0020-mcp-tools-in-the-module-contract.md)):
  `describe` lists them, and `skali mcp list` and `skali mcp call` try them from the command line,
  as a user or as an anonymous caller;
- MCP at `/mcp` (streamable HTTP, stateless, read-only), for anonymous callers: an admin turns it
  on, allows anonymous access, names the server and writes its instructions on the MCP page at
  `/admin/mcp`, which also has the address to paste into an LLM client. Login over MCP is not
  there yet. The endpoint answers 60 requests a minute per address unless an admin sets another
  limit on that page, from 10 to 600 (then 429; behind a proxy, set
  `SKALI_CLIENT_IP_HEADER`), refuses a request whose `Origin` is not the deployment's own,
  writes one log line per tool call (not to the audit log), and returns a result above 30 000
  bytes in parts: the answer names the marker to pass as `next_part` in the next call;
- one timezone for skali, `Europe/Stockholm` until an admin sets another with
  `skali settings timezone <name> --as <admin>`, on the General page at `/admin/general` or with
  `PUT /api/admin/settings` ([ADR 0030](docs/adr/0030-one-timezone.md)). A tile reads it
  with `ctx.timezone()`, as the calendar does;
- one language for skali, English or Swedish: an admin chooses it on the General page, with
  `skali settings language <name> --as <admin>` or with `PUT /api/admin/settings`. Until then it
  is the panel config's `language`, else English
  ([ADR 0032](docs/adr/0032-interface-language.md)). Resetting the theme leaves it;
- build variants: `variants/<name>.json` lists the tiles, as `{ "tiles": [...] }`, and
  `just build <name>` builds a `skali` program with exactly those;
- the program: `skali describe [--json]`, `skali serve` and
  `skali admin create`, with a health check, login for an admin created
  from the command line, and the panel as each visitor sees it;
- users without an email address
  ([ADR 0037](docs/adr/0037-registered-users.md)): an admin registers one with a name, on the
  Users page or with `skali admin users register --name <name> --as <admin>`. Such a user cannot
  log in and gets no mail until an admin adds an address, which invites them: on the Users page or
  with `skali admin users set-address`. `skali admin users`, `groups`, `roles` and `tiles` name a
  user by email or by `--id`. A module lists and registers
  users with `ctx.users()`, which also gives who holds one of the module's own tiles,
  and is told of a deletion with `on_user_deleted`;
- groups and grants, through the Groups page, the admin API and `skali admin`: who is in
  which group and which groups get which tile;
- the `hello` demo tile, and `just new-tile <id>`, which creates a tile with a backend and one
  page, its texts in `frontend/src/texts/`: English and Swedish in skali, one language in a
  variant repo, shown whatever the setting is;
- the `calendar` module, as far as its sources, their sync and a list of the events: an admin keeps the Svenskalag
  calendars on the page at `/calendar/admin` or with `skali calendar source`, those who are given
  the sync tile fetch every event of one on the page at `/calendar/sync` or with
  `skali calendar sync` (with a dry run), and `skali tick` syncs daily; those who are given the
  club calendar see the events in a list with filters on the page at `/calendar`, and an LLM lists
  them over MCP; those who are given the edit tile add, edit and delete events of their own, on the
  calendar's pages or with `skali calendar event`; those who are given the game schedule see the
  matches and cups on the page at `/calendar/games`, and an LLM lists the games and their seasons
  over MCP
  ([spec](tiles/calendar/README.md));
- the `context` module, as far as crawling, search and MCP: an admin sets up the organization's
  website on the page at `/context/admin`, `skali context crawl` fetches it, one run at a time,
  `skali tick` runs the scheduled crawl of what is due,
  `skali context status` shows how the library stands, the page at `/context/search` and
  `skali context search` search it, and an LLM searches, lists and reads it over MCP; an admin
  also uploads Word, ODT, PDF, Markdown and text files to it on the Documents tab
  ([spec](tiles/context/README.md));
- the `teams` module, as far as its settings, the team list and a page of the teams: an admin
  saves the address of the club's team list and the headings of its team pages on the page at
  `/teams/admin`, **Sync now** there or `skali teams sync` imports the teams on the list with their
  coaches and weekly practices, that page shows the progress, the result and the earlier syncs, the
  page at `/teams` shows the teams, an admin adds the teams, coaches and practices the website does
  not have, and an LLM lists them over MCP
  ([spec](tiles/teams/README.md));
- a first frontend: the panel as cards under section headings in the browser, with its name,
  welcome section, sections and order from the panel config, and an edit view for admins,
  started from the menu, that shows switched-off tiles too and opens an edit box on a tile, to
  switch it on or off and to choose who may use it: groups, single users, all logged-in users or
  the public
  ([ADR 0017](docs/adr/0017-panel-layout-in-build-theme-in-admin.md)); admin pages for users,
  groups, the theme, MCP and the timezone (a reset of the theme, on the page or with
  `DELETE /api/admin/theme`, is about its colours only and leaves the logo and the background
  image; once stored, the club has no colours of its own and follows skali's default; the colours
  from before the last change can be brought back, on the page or with
  `POST /api/admin/theme/undo`; the audit log has either reset as `theme.reset`, with the
  colours from before); login and logout, a page at `/setup`
  where an invitation, setup or reset
  link sets a password, an account page at `/account` with the password
  change, and a not found page (`frontend/client`, `frontend/kit`,
  `frontend/ui`);
- tile pages: a tile's `frontend/` folder gives pages for the routes its backend
  declares, built into the variants that list the tile
  ([ADR 0014](docs/adr/0014-tile-frontend-contract.md)); `hello` has its greeting
  page at `/hello`. The build checks that contract: `just test` refuses pages and
  declared routes that do not match, `just lint` a forbidden import;
- the command interface, lint, tests and CI, with one browser smoke test of the whole stack
  (`frontend/smoke`).

Pages are designed from the [catalogue](frontend/kit/README.md) of the UI kit, and
take their colours from a theme of five roles (hero, primary, accent, secondary and page);
`just lint` refuses hard-coded ones
([ADR 0019](docs/adr/0019-colour-roles-and-form-language.md)).

`just lint` also refuses a text that is written into a page and not kept in a text file
([ADR 0032](docs/adr/0032-interface-language.md)). Every page of skali is moved, so this repo has no
list of old pages, and it never gets one again. A variant repo whose own pages are not moved yet
makes its list once, with `just lint --list-old-pages`, when it takes a version of skali with this
check: `eslint-suppressions.json`, a count for each file. A new text in a listed file fails lint,
and so does a count higher than what is left. `just fmt` shortens the list and removes it when it is
empty.

The same goes for writing a date or a number and comparing names: `just lint` refuses `Intl`,
`toLocaleString` and its relatives, and `localeCompare` outside the kit's helpers, so that they
follow the chosen language. `just lint --list-old-pages` lists these too.

Not there yet: the first real tile, context, login over MCP, and deployment beyond
[the local cluster](#the-local-cluster). The order is in
[ADR 0010](docs/adr/0010-single-frontend-built-in-tiles.md), section 5.

## Getting started

You need [just](https://just.systems); `just setup` installs the rest,
the Rust toolchain, Node, pnpm and the smoke test's browser among it.

The Rust version is pinned in `rust-toolchain.toml`; bumping it is a pull
request of its own that changes that file. rustup looks for the file from
the folder a build runs in, so a variant repo does not see the one inside
its `skali/` submodule. It links it once, from its root, and commits the
link; a new skali version then brings its Rust version along:

```
ln -s skali/rust-toolchain.toml rust-toolchain.toml
```

A variant's own CI installs that version with `rustup toolchain install`.

Once a week Dependabot proposes updates of skali's dependencies: the small ones
in one pull request each for Rust, the frontend, the actions and the images, and
each new major version in its own (`.github/dependabot.yml`, which also says
what it does not cover).

`just lint` checks a repo's GitHub workflows with
[zizmor](https://docs.zizmor.sh): every action must be pinned to a commit
(`uses: <action>@<commit> # vX.Y.Z`). A variant's CI that has workflows
installs the checker with `skali/scripts/zizmor-install.sh` before it lints.

```
just setup            install tools, the git hooks and the Claude Code plugins
just up               make the machine ready for the checks: check that Docker runs, start the
                      local Postgres when it is not running and wait until it accepts
                      connections; prints a line for each, already up, started or missing with
                      how to fix it, and fails when one is missing. With SKALI_DATABASE_URL set,
                      that database is used instead of the local one. Says too how the local
                      cluster is (running, stopped, none, or unknown when k3d cannot answer),
                      which never makes it fail.
                      The local Postgres has the Docker restart policy unless-stopped (given by
                      `just db-up` too, and to a container made without it), so it comes back
                      after a reboot unless you stopped it
just ready            the same check without starting anything: silent when Docker and the
                      database are ready, else a line per missing piece and it fails; the
                      local cluster is not looked at
just down             stop what `just up` started: it runs `just db-down`, which removes the
                      local Postgres container and with it its databases
just db-sweep         drop the test databases that test runs left behind when they were killed:
                      those named skali_test_<pid>_<counter>_<nanos> whose process is gone,
                      that are older than an hour and that have no connection. It drops them
                      without force, so a database that gets a connection in between is kept.
                      Says how many it dropped and kept, and touches no other database. It looks
                      at the database of SKALI_DATABASE_URL, else at the local one; with none
                      reachable it does nothing and says so. It sees only this machine's
                      processes: a run elsewhere that holds a database for over an hour with
                      no connection to it looks dead. Nothing runs it for you
just build demo       build the demo variant: the program and the frontend, with a type
                      check of the panel app and of each tile's pages
just dev demo         build, start the local database, migrate it and serve: open
                      http://localhost:5173 (the program itself is on 127.0.0.1:8080);
                      without a name it serves the repo's only variant, else demo; a second
                      copy runs on other ports, see below
just admin-create demo ann@club.example   create an admin on the local database and print
                      the one-time setup link
just admin demo audit --as ann@club.example   print the audit log (logins, logouts, link redemptions, admin actions) as JSON, newest
                      first; any `skali admin` command can be run this way
just mail demo test --to bo@club.example --as ann@club.example
                      send a short test mail, to check the mail settings; `--as` must be an admin,
                      and the command exits non-zero when the mail was not sent
just run demo calendar source list --as ann@club.example
                      run any command of the program on the local database, here a tile's own;
                      `--as` names the user it runs as, by an active account's email
just run demo settings timezone --as ann@club.example
                      print skali's timezone; give a tz database name, for example
                      `Pacific/Auckland`, to set it
just run demo settings language --as ann@club.example
                      print the language in force and where it comes from; give `en` or `sv` to
                      choose it
just run demo secret-key new
                      print a new key for SKALI_SECRET_KEY, which encrypts a stored mail
                      password
just run demo settings mail --as ann@club.example
                      print the mail settings in force and where they come from; `set` stores
                      the mail server's and `clear` removes them ([Mail](#mail))
just run demo mcp list
                      the MCP tools an anonymous caller may call, or with `--as` a user's;
                      `mcp call <tool> '<json>'` runs one
just tick demo        run what is due in every module once, on the local database
just seed demo       load example users with known passwords into the local database
                      (development only; refused in production)
just package demo     build the images of the demo variant (needs only Docker), see below
just cluster-up       create or update the local Kubernetes cluster, see below
just cluster-down     remove the local cluster and all its data
just argocd-up        Argo CD runs the test environment and the rehearsal, see below
just try [--recreate-database] [<number>...]
                      put the latest main, and pull requests, into the test environment
just release          release what has changed on main; CI runs it, see below
just deploy           show what production runs and what is newer; changes nothing
just deploy v0.3.0    open the version pull request that moves production to that release
just github-settings [repo] [--apply]
                      compare a GitHub repo's settings (default skali) with .github/settings.json
                      and name each difference; only the maintainer sets them, with --apply and an
                      admin login (skali only)
just status demo      what runs in the local cluster and whether it is healthy
just logs demo        the logs of api and its migration in the local cluster
just cluster-run demo tick
                      run a skali command in the local cluster, see below
just cluster-trust    make this machine and your browsers trust its authority (asks for sudo)
just describe demo    show what the build contains
just tiles demo       list its tiles and whether the panel config has them
just fmt              format the code, the frontend with Prettier, and shorten the list of
                      pages with written-in texts or their own locale calls
just lint             format check and static analysis; for the frontend Prettier,
                      ESLint (which keeps tile frontends to their imports and texts in their
                      text files, and smoke tests to the fixtures' test) and the type check;
                      for GitHub workflows zizmor
                      (--list-old-pages once: list the written-in texts and locale
                      calls that are there)
just lint-file <path> fast check of one file
just test             all tests; every variant's tile list and panel config checked,
                      and the test variant, which has every tile, built and checked,
                      its tiles' pages against the declared routes too (in skali the
                      demo, which must list every tile; in a variant repo one
                      generated in .skali/test/); in skali a tile's texts must be in
                      English and Swedish; a full run ends with the browser
                      smoke test, on a database of its own
just test hello       the tests of one tile or crate (--rust, --frontend and
                      --no-variants narrow a run too)
just test --smoke     only the browser smoke test (skali only)
                      (in a variant repo, fmt, lint and the tests of crates and frontend
                      packages cover its own code only, nothing under skali/)
just selftest         test the recipes the way a variant repo uses them (skali only)
just ci               the full run: lint, test, selftest (a variant's CI runs it)
just ci-gate          what skali's CI runs: lint, then test
just clean            remove this checkout's build output, target/
just clean-worktrees  list the git worktrees and remove those whose work is merged
                      (--dry-run only lists, see below)
```

`just package <variant>` builds two images with Docker: the program,
`skali-<variant>`, and the frontend's web server, `skali-<variant>-site`.
Both run as a non-root user, and the program needs no volume. skali's own
release build runs inside the image build, so the host needs no Rust or
Node. The first build is slow; later ones reuse Docker's caches. A tag
follows the content of its image, so an unchanged image keeps its tag. The
full names are the only thing on stdout, for scripts:

```
program=skali-demo:<tag>
site=skali-demo-site:<tag>
```

The build context is the repo being built, without `.git`, build output,
`node_modules` and the local secrets (`.env`, `*.dec.env`,
`.boundary-words`). The panel config is therefore found only in the repo's
root, not in another folder where `just` is invoked.

`just clean-worktrees` prints branch, state and size for each worktree. A
branch or commit on `origin/main`, or with a merged pull request, is removed
together with its local branch. A branch whose pull request was closed
unmerged only loses its `target/`; `--closed` removes it too.
`--targets-only` deletes only `target/` folders. It never touches the main
checkout, the current worktree, a locked worktree, one with uncommitted
changes, or one that a running program works in. Without `gh` only the
`origin/main` rule applies. It does not fetch, so run `git fetch` first.

Worktrees each build their own `target/`. Within one checkout the workspace,
the variant programs and the selftest's scratch repo build into it, so their
dependencies are compiled once, apart from those that test-only features
change. A single agent working alone can go further and set
`CARGO_TARGET_DIR` to one folder for all its worktrees. It is not the
default: cargo locks a target folder while it builds, so parallel agents
would wait for each other. Two checkouts that build the same variant at the
same time can also end up with each other's program, and `just clean` and
`just clean-worktrees` leave the shared folder alone.

The program reads the database from `SKALI_DATABASE_URL`. `skali migrate`
applies the pending migrations; `skali serve` refuses to start while any
are pending; `skali describe` needs no database. `skali serve` and
`skali admin create` also need `SKALI_PUBLIC_URL`, the address of the
deployment, used to build links, as do `skali admin users invite`,
`password-link` and `set-address`; `skali tick` reads it too, for the links
of its mails. `SKALI_ENVIRONMENT` is `development` or `production`
(default). `just dev` sets `development` and, unless it is
set, `http://localhost:5173`, the frontend dev server, which passes `/api`
on to the program. Behind a proxy, set `SKALI_CLIENT_IP_HEADER`
(for example `X-Forwarded-For`) so the login throttle sees the client's
address; when unset, forwarding headers are ignored. Requests that change
something (POST, PUT, PATCH, DELETE) must carry an Origin (or, lacking it,
a Referer) equal to `SKALI_PUBLIC_URL`, else they answer 403
`{"reason":"cross_site"}`. When `SKALI_BOOTSTRAP_ADMIN_EMAIL` is set and
no admin exists, `skali serve` creates that admin at start and logs its
one-time setup link (the only link ever logged).

```
curl http://127.0.0.1:8080/api/healthz
curl http://127.0.0.1:8080/api/panel
```

### Mail

skali sends the mail of its modules through one SMTP server (ADR 0031). Its settings are the
deployment's or an admin's (ADR 0033), for `skali serve`, `skali tick` and the modules' commands
alike. The deployment's are environment variables:

| Variable | Meaning |
| --- | --- |
| `SKALI_SMTP_HOST` | the server's host name |
| `SKALI_SMTP_PORT` | its port; 587 when unset |
| `SKALI_SMTP_TLS` | `starttls` (when unset), `tls` or `none` |
| `SKALI_SMTP_USER` | the user to sign in as, if the server asks for one |
| `SKALI_SMTP_PASSWORD` | that user's password |
| `SKALI_SMTP_FROM` | the address every mail is from and answered to: one bare `name@domain` |
| `SKALI_SMTP_FROM_NAME` | the name shown with it |
| `SKALI_SMTP_TEST_INBOX` | `true` when the server keeps the mail for someone to read and delivers none; `false` when unset |

When any of them but `SKALI_SMTP_TEST_INBOX` is set, they are the settings, as a whole. When none
is, the settings an admin has stored are used. An admin stores them in the Mail part of the General
page at `/admin/general`, over `GET` and `PUT /api/admin/mail`, or with the command. While the
deployment's settings are in force the page shows them read-only. "Send a test mail to me" there
(`POST /api/admin/mail/test`) sends a test mail to the admin's own address by the settings in force,
and says why when it cannot.

```
skali settings mail set --host smtp.club.example --from panel@club.example \
    [--port 587] [--tls starttls] [--from-name "Example Club"] [--test-inbox] --as ann@club.example
skali settings mail set --host smtp.club.example --from panel@club.example \
    --user panel@club.example --password-stdin --as ann@club.example < password-file
skali settings mail --as ann@club.example
skali settings mail clear --as ann@club.example
```

**The user** is usually the same as the sender address, so `--user` can be left out: with
`--password-stdin` and no `--user`, the `--from` address signs in. The page does the same when
User is left empty and a password is typed. For a server that asks for no login, give neither.

A stored setting holds from the next send, without a restart. `set` and `clear` are refused while
the deployment's settings are in force.

**A password** is read from standard input only, never from an argument, and is stored encrypted
with the deployment's key, `SKALI_SECRET_KEY`: 32 random bytes in base64, given to every process
that runs `skali` (`serve`, `tick` and the commands). Make one with `skali secret-key new`, and
keep it apart from the backups: without it, or with another key, the password cannot be read, mail
is not set up, and the password has to be typed again. A `SKALI_SECRET_KEY` that is not 32 bytes in
base64 stops skali from starting. With no key, settings without a login can be stored, but not a
password. A change of server, port, encryption or user clears the stored password unless the same
change gives one; a change of the sender keeps it.

With neither, skali starts and every send fails with `mail is not configured`. With the variables
only partly filled in (no host or no sender address, a user without a password, or a login together
with `none`), or with a sender address that is not one bare address, skali does not start and says
which setting is wrong. The server's certificate has to be
signed by a public authority: skali trusts the roots built into it, not those of the machine.

Each recipient gets a mail of their own, with a Message-ID at the domain of the sender's address,
which may take at most 30 seconds. When the server cannot
be reached, or a mail takes that long, the rest of the addresses of that send are not tried. skali
logs one line per send, with the module and how many addresses there were and failed, and never an
address: at INFO when all went, at WARN with the reasons (such as `cannot connect`, `timed out` or
`refused (550)`) when any failed, never with the server's own text.

### A second copy

`just dev` can run again next to a copy that is running, for example from
another worktree to try out a pull request. The second copy needs ports and
a database of its own. Create the database once:

```
just db-up
psql postgres://postgres:skali@localhost:54329/skali -c 'CREATE DATABASE skali_second'
```

Then give these settings to every command of the second copy, in each
terminal that runs one:

```
export SKALI_PUBLIC_URL=http://localhost:5174
export SKALI_ADDR=127.0.0.1:8081
export SKALI_DATABASE_URL=postgres://postgres:skali@localhost:54329/skali_second
just dev demo
```

In a second terminal, with the same three `export` lines and while `just dev`
runs (it migrates the database):

```
just seed demo
just admin-create demo ann@club.example
```

The frontend is served on the port of `SKALI_PUBLIC_URL`, which must be
`http://localhost:<port>`. A port that is taken stops `just dev`; it never
picks another one. A browser shares the cookies of `localhost` between
ports, so log in to the second copy in a private window or another browser
profile, or it logs you out of the first one.

## The local cluster

**Nothing important belongs in this cluster.** `just cluster-down` deletes everything in it. Only
the rehearsal is [backed up](#backups), and to this same machine.

`just cluster-up [variant]` runs skali in a Kubernetes cluster on your own machine
([ADR 0026](docs/adr/0026-first-local-cluster.md)). It creates the cluster (k3d), installs
cert-manager, CloudNativePG with its Barman Cloud plugin (for [backups](#backups)) and
[Mailpit](#mail-in-the-local-cluster), builds the variant's images,
loads them into the cluster, installs the Helm chart in `deploy/chart` and ends by printing an HTTPS address that it has checked, the one
[its values file](#the-values-file) sets, such as `https://skali-demo.localhost`. Without a variant
it takes the repo's only one, else `demo`.
Run it again after a change to [update the deployment](#updating-and-what-is-kept).
A deployment that Argo CD owns is left to it, see [The test environment](#the-test-environment).

What runs there, all on that one address:

- `site`, the frontend's web server;
- `api`, `skali serve`, which answers `/api` and `/mcp`, in production mode with JSON logs;
- `tick`, a CronJob that runs `skali tick` once a day, see [Running the tick](#running-the-tick);
- one Postgres 17 with the locale `en_US.utf8`. CloudNativePG makes up its password and keeps it in
  the cluster; skali's user owns its database and is no superuser.

An update stops the old `api` before an init container runs `skali migrate`, and the new one starts
after that. If the migration fails, `skali serve` does not start: the pod's status shows
`Init:Error` or `Init:CrashLoopBackOff`, and the container `migrate` logs why; `just status` shows it
as the reason that `api` is down.

**An update during a tick keeps skali down until the tick ends.** `skali migrate` waits for a running
tick, so that the old and the new version never use the database at once. It waits 5 minutes at most
per try, then fails and says that a tick is running; Kubernetes tries again. `just cluster-up` waits
10 minutes: when that runs out it says that a running tick can be the cause, and the update still goes
on by itself when the tick ends.

There is no admin
until [you make one](#the-first-admin-and-other-commands).

It needs Docker, a free port 443, and k3d, kubectl and helm, which `just setup` installs in
`~/.local/bin`. There is one cluster per machine, shared by all variants and repos. Only the HTTPS
port and the cluster's own API are published, both on 127.0.0.1. The recipes use a kubeconfig of
their own, in `~/.local/share/skali/` (or under `XDG_DATA_HOME`), and never your current one.

The certificate comes from a certificate authority of your own, made on the first run in
`~/.local/share/skali/authority/`. It can sign for `localhost` names only, its key is readable by
you only, and `just cluster-down` keeps it. Your machine does not trust it by itself, so a browser
warns until you have run `just cluster-trust`.

### The values file

A variant is deployed with a values file of its own: `deploy/<variant>/values.yaml` in a variant
repo, `examples/<variant>/values.yaml` in skali. It is all a variant repo adds: the recipes, the
image build and the chart are skali's, and it writes no Kubernetes manifests. The smallest one that
works is one line, here `deploy/club/values.yaml` of a club's variant `club`:

```yaml
address: skali-club.localhost
```

The address is a host name under `.localhost`, one per deployment, since the local certificate
authority signs for no other. The variant is installed as `skali-<variant>`, with a database of its
own, next to whatever else runs in the cluster. Everything else has a default; set only what differs:

```yaml
address: skali-club.localhost
database:
  size: 5Gi # the storage of the database
tick:
  schedule: "30 4 * * *" # cron's five fields
  timeZone: Europe/Helsinki
resources:
  api:
    limits:
      memory: 2Gi
```

A deployment that is to send mail ([Mail](#mail)) names its SMTP server, and the Secret in its
namespace that holds the password. skali does not make that Secret:

```yaml
mail:
  host: smtp.club.example
  # port: 587 and tls: starttls when left out
  user: panel@club.example
  from: panel@club.example
  fromName: Example Club
  # testInbox: true when the server delivers no mail
  passwordSecret:
    name: mail
    key: password # also when left out
```

An admin can instead store the mail server's settings in skali ([Mail](#mail)). To store a
password too, the deployment names a Secret that holds its key, `skali secret-key new`'s output.
skali does not make that Secret either:

```yaml
secretKeySecret:
  name: skali
  key: secret-key # also when left out
```

`deploy/chart/values.yaml` holds the defaults and `deploy/chart/values.schema.json` describes each
value. A value the chart does not know, such as a misspelled one, is refused with its name before
anything is built. `just cluster-up` passes the images itself. A variant's `just test` needs neither
the file nor helm.

### Mail in the local cluster

**No mail leaves your machine.** `just cluster-up` installs Mailpit, a fake SMTP server with a web
inbox (`deploy/cluster/mailpit.yaml`), and points the SMTP settings of what it installs at it. Every
mail skali sends shows at <https://mailpit.localhost>, whoever it was addressed to, and skali is
told that it is a test inbox (`SKALI_SMTP_TEST_INBOX`). A values file's
own `mail` settings are left out there as a whole, and the file is not changed. The inbox needs no
login, is shared by all local deployments, and is emptied when Mailpit's pod is replaced.

`just argocd-up` installs Mailpit too, before it hands the demo to Argo CD. The test environment
(`skali-demo`) sends its mail there: its Application in `deploy/cluster/argocd/application.yaml` sets
the same settings, so they hold after `just try` and `just argocd-up` alike. The rehearsal of
production gets none and sends no mail.

**The inbox in a browser** needs `just cluster-trust` once, like every other `*.localhost` address
of the cluster: Mailpit's certificate is signed by the cluster's own authority.

**To see the weekend post arrive,** open Weekend post settings as an admin and, on the tab
Recipients and weekly mail, turn the weekly mail on, set the weekday to today's, and add a recipient (any address, such as
`someone@example.com`: it ends up in Mailpit). Then run the tick:

```
just cluster-run demo tick
```

The post for the first weekend after today shows in the inbox, with its text and its picture. Each
weekend is mailed only once: a second tick sends nothing for the same weekend, and the
deployment's database keeps that record. To try again, wait for the next
weekend or use another deployment.

### Updating, and what is kept

**`just cluster-up` keeps the data, `just cluster-down` deletes it.** After `just argocd-up` the
demo is updated by [`just try`](#the-test-environment) instead.

Run `just cluster-up` again after a change to the code. Only what the change altered is replaced,
and without a change nothing is. Users, groups, grants, settings and content stay, and whoever is
logged in stays logged in. When there is nothing to migrate, skali does not answer for a few seconds
between the old version and the new one. The same command starts a cluster that is stopped, for
example after a restart of the machine, with its data. Starting a stopped cluster takes longer than
an update, now and then a few minutes.

A crawl that was started from the admin page is cut off when an update replaces `api`, and shows as
interrupted; start it again when the update is done.

### Seeing what runs, and why something does not

```
just status demo   api, site, the database and its backups, the certificate and the last ticks
just logs demo     the log of api: its migration, then skali serve
```

`just status` shows under each part that is not healthy its last log lines, or what the cluster says
about it, and ends with the names of those parts. It exits 0 only when every part is healthy, and 1
when it prints "not healthy", so that a script or a scheduled job can tell. `just logs` shows the
run that ended when a container keeps restarting. Both only ever act on the local skali cluster, and take the name of a
variant or of another deployment in it, such as `demo-production` (namespace `skali-demo-production`).

When an install fails, `just cluster-up` ends non-zero, names the part that failed and shows its log
or its events. Look further with `just status <variant>` and `just logs <variant>`.

### The first admin and other commands

`just cluster-run <variant> <args...>` runs `skali <args...>` in the cluster, as `just run` does on
the local database: stdout holds the command's own output, errors are plain text on stderr, and the
exit code is the command's. It only ever acts on the local skali cluster.

The first admin is made with it:

```
just cluster-run demo admin create --email ann@club.example
```

It prints a one-time setup link that starts with `https://skali-demo.localhost`. Open it, set a
password and log in. The link goes to your terminal only and is never written to skali's log.

```
just cluster-run demo tick                                       run what is due now, by hand
just cluster-run demo calendar source list --as ann@club.example   any other command
```

`skali admin` names a user by email, or by id, which is the only way to a user registered without
an address. `users list` prints every user with its id:

```
just cluster-run demo admin users list --as ann@club.example
just cluster-run demo admin groups add-member --name coaches --id 7 --as ann@club.example
just cluster-run demo admin users set-address --id 7 --email bo@club.example --as ann@club.example
```

`--id` works where `--email` does in `admin users`, `admin groups` and `admin roles`, and where
`--user` does in `admin tiles grant` and `revoke`. `set-address` does what the Users page does: the
user is invited, the one-time link is printed and, when mail is set up, mailed, and the user is
active once a password is set. It also corrects the address of a user who is still invited.

**`cluster-run` cannot see files on your machine.** The command runs in the container, so
`skali calendar sync <name> --file <path>` reads a file in the container, not one in your folder,
unlike `just run`. `seed` is refused, since the cluster runs in production mode.

### Trusting the authority

`just cluster-trust` is a step you choose to take, once; nothing else in skali asks for it. It adds
the authority's certificate, never its key, to:

- the machine's trusted certificates, for `curl` and other programs, as
  `/usr/local/share/ca-certificates/skali-local-authority.crt`. This part, and only this, runs with
  sudo (Ubuntu and Debian).
- your browsers' own stores: `~/.pki/nssdb` (Chrome and Chromium), a Chromium snap's, and each
  Firefox profile's, also a snap's or a flatpak's. It uses `certutil`, which `just setup` installs.

What is trusted is your own authority, which can sign for `localhost` names only: it cannot vouch
for any other site. It stays trusted after `just cluster-down` and `just cluster-up`. Run the
command without sudo; it lists what it will change before it asks for your password, and it is safe
to run again, also after the authority was made anew. Restart open browsers afterwards, and run it
again for a browser or Firefox profile that is new since.

Claude Code on this machine needs it too, to connect to the address that the MCP page shows: it
trusts what the machine trusts, and nothing has to be set in it. Without the step the connection
fails with `UNABLE_TO_VERIFY_LEAF_SIGNATURE`.

```
claude mcp add --transport http skali https://skali-demo.localhost/mcp
```

To undo it:

```
sudo rm /usr/local/share/ca-certificates/skali-local-authority.crt
sudo update-ca-certificates --fresh
for db in ~/.pki/nssdb ~/snap/chromium/current/.pki/nssdb \
    {~/.mozilla,~/.config/mozilla,~/snap/firefox/common/.mozilla,~/.var/app/org.mozilla.firefox/.mozilla}/firefox/*/; do
    [ -f "${db%/}/cert9.db" ] && certutil -D -d "sql:${db%/}" -n 'skali local authority'
done
```

## Secrets

Secrets are in git, encrypted with [sops](https://github.com/getsops/sops) and
[age](https://github.com/FiloSottile/age), and decrypted on your machine only
([ADR 0035](docs/adr/0035-secrets-backups-and-restore.md)). Argo CD has neither the key nor the
secrets. `just setup` installs sops and age in `~/.local/bin`.

A deployment's secrets are the file `secrets.enc.env` beside its values file, in the repo the recipe
is run in: `deploy/<variant>/secrets.enc.env` in a variant repo, and in skali
`deploy/production/secrets.enc.env` for the rehearsal, `demo-production`. skali's repo is public and
holds the secrets of its own deployments only; those of a real deployment belong in a private repo
of that deployment. `.sops.yaml` in the root of a repo names the public keys its files are encrypted
to:

```yaml
creation_rules:
  - path_regex: \.enc\.env$
    age: age1... # your public key: age-keygen -y ~/.config/sops/age/keys.txt
```

| Command | What it does |
| --- | --- |
| `just secrets-key` | makes this machine's age key, once; an existing one is never overwritten |
| `just secrets-edit <deployment>` | opens the decrypted file in your editor (`SOPS_EDITOR` or `EDITOR`) and saves it encrypted; also makes a new file |
| `just secrets-apply <deployment>` | decrypts it and puts it into `skali-<deployment>` in the local cluster; safe to run again |
| `just secrets-check <deployment>` | checks your age key without showing it: that it is there, that the deployment's secrets are encrypted to it, and that only you can read it |
| `just secrets-rekey <deployment>` | encrypts its secrets anew for the keys `.sops.yaml` names, and checks that the file decrypts with your key; see [a changed key](#a-changed-key) |

Secrets reach the cluster only when `just secrets-apply` is run, also after a change that is merged.
The file holds the access to [the backup storage](#the-backup-storage), which becomes the Secret
`backup-storage`, and nothing else yet; a name the recipe does not know is refused:

```
BACKUP_STORAGE_ACCESS_KEY_ID=skali-backups
BACKUP_STORAGE_SECRET_ACCESS_KEY=<a long random text, such as openssl rand -hex 24 prints>
```

### Keep the age key safe

The key is `~/.config/sops/age/keys.txt` (or the file `SOPS_AGE_KEY_FILE` names), readable by you
only. **The key stays on your computer**: the recipes read it from that file every time.
**The copy in your password manager is a backup**, for the day the file is gone, so do not delete
the file once the copy is saved. **Without the key the secrets in git cannot be read**, and a lost
cluster cannot be rebuilt. Make the copy once, right after `just secrets-key`:

1. Make a secure note in your password manager, for example "skali age key".
2. In a terminal of your own, not one that is recorded, shared or read by a coding agent, run
   `cat ~/.config/sops/age/keys.txt`.
3. Copy the whole output into the note and save it. The line that starts with `AGE-SECRET-KEY-` is
   the key.
4. Clear the terminal (`clear && printf '\033[3J'`), and copy some other text so that the key does
   not stay in the clipboard.

Never put the key in a repo, a mail or a chat. `just secrets-check <deployment>` tells you that the
key is in place, without showing it. When others on the computer can read the file,
`just secrets-edit`, `just secrets-apply`, `just backup-storage-up`, `just db-restore` and
`just db-backups-remove` warn and go on, and so do `just cluster-up` and `just argocd-up` when they
make a removed backup storage again; `just secrets-check` and `just secrets-rekey` refuse.
`chmod 600` on the file puts it right.

`just secrets-edit` refuses a key that the deployment's secrets are not encrypted to, before it opens
the editor, also when another of your keys could read them.

#### A new computer

The new computer gets the same key, from your copy. Do not run `just secrets-key` there: it would
make another key, which cannot read the secrets.

1. Clone the repo and run `just setup`.
2. Make the key file with your editor, readable by you only, and paste the note from your password
   manager into it:

   ```
   mkdir -p ~/.config/sops/age && (umask 077 && touch ~/.config/sops/age/keys.txt)
   "${EDITOR:-nano}" ~/.config/sops/age/keys.txt
   ```

3. `just secrets-check <deployment>`.

When the old computer is not to be used again, delete its key file. When it is lost or stolen, the
key has leaked.

#### A changed key

The secrets are encrypted anew to the new key. The old key is needed to do it.

1. Set the old key aside and make the new one:

   ```
   mv ~/.config/sops/age/keys.txt ~/.config/sops/age/old.txt
   just secrets-key
   ```

2. Copy the new key to your password manager, in a note of its own, as above.
3. In `.sops.yaml` of every repo with secrets, put the new public key in place of the old.
4. For every `secrets.enc.env`, from the root of its repo:

   ```
   just secrets-rekey <deployment> --old-key ~/.config/sops/age/old.txt
   ```

   The rehearsal, `demo-production`, takes `--production` as well. The recipe refuses a key file
   that others can read, and leaves the file as it was when the new key could not read it.

5. `just secrets-check <deployment>` for each deployment, and commit.
6. Delete `~/.config/sops/age/old.txt` and the old note.

#### A leaked key

Somebody else may have the key: the file or the note has been seen, or the computer is lost or
stolen. **A new key is not enough.** Git keeps the old files, and the leaked key still reads them,
so **the secrets themselves are changed too**.

1. Do all of [a changed key](#a-changed-key). Without the computer, take the old key from your
   password manager and put it in `old.txt`, readable by you only.
2. Give every deployment new secrets: `just secrets-edit <deployment>`, and write a new value for
   each name, such as `openssl rand -hex 24` prints. Commit.
3. Put them in use: `just secrets-apply <deployment>`, and `just backup-storage-up <deployment>`,
   which starts the storage again with the new access and keeps its backups.

## The backup storage

**It is on the same machine as the cluster, so it is a rehearsal and no protection:** a lost disk
takes the database and its backups with it.

It is [RustFS](https://github.com/rustfs/rustfs), an S3 server in one container,
`skali-backup-storage`, on the cluster's Docker network only. It has no port on your machine and no
other machine reaches it; in the cluster it is `http://skali-backup-storage:9000`. The
[backups](#backups) go there.

| Command | What it does |
| --- | --- |
| `just backup-storage-up <deployment>` | starts it with the access in the deployment's secrets; needs the cluster's network, so `just cluster-up` first |
| `just backup-storage-down` | stops it and keeps what is in it, until the next `cluster-up` or `argocd-up` |
| `just backup-storage-delete` | deletes it and every backup in it |

Its data is the Docker volume `skali-backup-storage`, which `just cluster-down` leaves alone and only
`just backup-storage-delete` removes. It starts again after a restart of the machine, unless it was
stopped. `just cluster-up` and `just argocd-up` start one that was stopped, and make one that was
removed again on the kept volume, for a deployment with backups; `just backup-storage-up` does the
same. `just status` says when it is down. In the rehearsal:

```
just secrets-apply demo-production
just backup-storage-up demo-production
```

## Backups

A deployment whose values say so is backed up to [the backup storage](#the-backup-storage), by
CloudNativePG's Barman Cloud plugin ([ADR 0035](docs/adr/0035-secrets-backups-and-restore.md)):

```yaml
backups:
  enabled: true # off by default
  retention: 7d # any moment this far back can be restored; older backups are removed
```

The rehearsal has them; the test environment and the examples do not. A base backup, a full copy, is
made as soon as they are switched on and then every night at 03:00 UTC, and every change (the WAL,
Postgres's log) is written as it happens. Switching them on restarts the database once. They are
[restored](#restoring) with `just db-restore`.

`just status <deployment>` shows the age of the latest backup and whether the log is being written,
or that the deployment has no backups. While a database's first base backup is being made, as right
after a switch to a restored one, it says that it is under way, and so is the log when the cluster
has not reported on it yet. A first backup that has not ended within an hour is stuck, and a
database with no backup and none being made is not healthy either. While the backup storage is down,
it says that, and that whether the log is written cannot be read. While the log is not written,
Postgres keeps it in the database's own storage, which fills up in time.

**Backups are filed under the database's own name**, in a place for each deployment:
`skali-backups/skali-<deployment>/<database>`; the database is `database` until it is restored into
another. CloudNativePG refuses to write where another database's backups are, and skali never turns
that check off. An empty database under such a name would still remove the old backups in time, all
but the newest, so `just cluster-up` and `just argocd-up` make none: they say so when the cluster
lacks a database that the storage has backups of (see [a cluster that is gone](#a-cluster-that-is-gone)).
To start over without the old data,
[`just db-backups-remove <deployment>`](#removing-the-backups-of-a-deployment-that-is-gone) removes
that deployment's backups.

**Before the first release with backups**, on a machine that already has the rehearsal:

```
just argocd-up                           installs the plugin and lets Argo CD install the new kinds
just secrets-apply demo-production       the access to the storage, as the Secret backup-storage
just backup-storage-up demo-production
```

A variant's own deployment can switch backups on in the local cluster in the same way.

### Restoring

```
just db-restore demo-production --to "2026-12-28 14:30:00+01:00"
```

It restores the backups as they were at that time into a **new** database, `database-<when it was
made>`, next to the running one. That one goes on as before; it is only marked so that neither Helm
nor Argo CD minds it after a switch. The time needs its time zone: an offset, or `Z` for UTC. A time
that the backups do not cover is refused, and the message says which they cover. It needs the backup
storage up and the local cluster running, and reads the access to the storage from the deployment's
[secrets](#secrets). `--from <database>` restores another database's backups than those of the one
in use. It ends by showing the time, the latest migrations, the number of users and of entries in
the audit log, and the newest of those entries.

The restored database is otherwise set as the chart has it, so its `spec.bootstrap` says `initdb`
also when it was restored. Where it came from is in two annotations on it, which stay after the
switch: `skali/restored-from`, the database whose backups it was restored from, and
`skali/restored-to`, the time in UTC.

```
kubectl -n skali-demo-production get cluster.postgresql.cnpg.io <name> -o jsonpath='{.metadata.annotations}'
```

The range that `just db-restore` gives ends when the log was last written, and Postgres also writes
it when nothing changed, so the last change can be earlier than the end of the range. For a time
after the last change that reached the storage, Postgres finds no change to stop at. `just
db-restore` then removes that new database and makes another, from the whole log after the last
backup before the time, which takes about as long again. It says which moment that database holds:
where the last transaction in the log ended, or the end of the backup when there is none after it. A
change that had not reached the storage is not in it.

While there is one backup and no log has been written since it, only the moment of that backup can
be restored: `just db-restore` names it, and takes that time and no other. Later times can be
restored to once the log has been written, within five minutes of a change.

Nothing uses the restored database until you switch to it, and Argo CD leaves it alone. The
database's name is the value `database.name` of the chart, `database` by default. The rehearsal
switches with `just deploy <version> --database <name>` and a merge; the version may be the one that
runs. A variant's own deployment sets `database.name` in its values file and runs
`just cluster-up <variant>`. Either way the old database is kept, until

```
just db-remove demo-production database
```

removes it. That refuses the one in use. Its backups stay in the storage.

#### Removing the backups of a deployment that is gone

A deployment's backups stay in the storage when its namespace or the cluster is removed, and while
they are there, `just cluster-up` makes no empty database under the same name. When the deployment is
not wanted back, such as after a trial of `just db-restore`, remove them:

```
just db-backups-remove club
```

It shows what it will remove (everything under `skali-backups/skali-club/`, the number of objects and
the time of the newest full backup) and asks before it does; `--yes` skips the question, for scripts.
**They cannot be got back.** Other deployments' backups and the storage itself are left, and
`just cluster-up club` then makes a new, empty database.

It needs the local cluster running, the backup storage up and the access in the deployment's
[secrets](#secrets); when its secrets file is gone, `just secrets-edit club` makes one with the
storage's access. It refuses while anything of the deployment is in the cluster. The rehearsal's
backups, `demo-production`, are removed only with `--production` as well.

#### A mistake in the data

1. `just db-restore demo-production --to "<a time before the mistake>"`, and look at what it shows.
2. `just deploy <the version that runs> --database <name>`, and merge the pull request.
3. Look in skali. What was written after that time is gone from the new database; the old one still
   has it until `just db-remove`.

#### Going back past a migration

`just deploy` refuses an older version when a migration lies between, since skali refuses a database
with migrations it does not know.

1. `just db-restore demo-production --to "<a time before the newer version was deployed>"`.
2. `just deploy <the older version> --database <name>`, and merge. It opens nothing, and says why,
   when the restored database has migrations that the version lacks.

#### A cluster that is gone

The backups are outside the cluster, so they are still there after `just cluster-down`. The age key
and the repo are all that is needed besides.

1. `just argocd-up`. It finds that the rehearsal's database is missing and leaves the rehearsal out.
2. `just secrets-apply demo-production` and `just backup-storage-up demo-production`.
3. `just db-restore demo-production --from database --to "<time>"`, with the name that step 1 gave.
4. `just deploy <the version that ran> --database <name>`, and merge the pull request.
5. `just argocd-up` again: Argo CD takes over the restored database.

A variant's own deployment does the same with `just cluster-up <variant>` in steps 1 and 5, and
`database.name` in its values file in step 4.

### Checking backups and restore from end to end

```
just rehearsal-check                 run it, and remove what it made
just rehearsal-check --keep          leave the deployment there, to look at
just rehearsal-check --own-cluster   run it in a cluster of its own, which it loses whole
```

It runs the steps above on a scratch deployment of its own on the local cluster, `e2e-101`
(namespace `skali-e2e-101`, backups under `skali-backups/skali-e2e-101/`), with the recipes a person
uses, and says of each step whether it passed. Run it after a change to backups, restore or deploy,
and on the `main` that becomes the release, before [every release that touches them](#releases).
It is skali's own, and not part of `just test`: it needs the local cluster with Argo CD (run
`just argocd-up` first), your age key, and about a quarter of an hour; it builds two
releases from your working copy. What it does and says is in
`~/.local/share/skali/rehearsal-check.log`. It steps through:

1. a scratch deployment with backups, from a release with backups, until `just status` shows a fresh
   backup and the log being written;
2. `just deploy` refusing a release from before backups, without `--without-backups`;
3. Argo CD's page showing no secret that can be read;
4. going back past a migration: `just deploy` refuses, `just db-restore` shows what it holds, and
   `just deploy --database` and a merge bring the older version back, with the data from before and
   not after; then forward again;
5. deleted data restored;
6. the deployment removed from the cluster and Argo CD, and brought back from the repo, the key and
   the storage;
7. `skali-demo` and `skali-demo-production` being as they were.

**What differs from production:**

- **GitHub is stood in for.** The repo is a bare repo on your machine, which a git server in the
  cluster's network hands to Argo CD. A `gh` of the script's own answers about releases and the
  version pull request; merging it moves `main` to its branch, without a review or CI.
- **The releases are built here** and loaded into the cluster: no CI, no `just release`, no
  registry and no digests. The newer one adds a migration that only the check has.
- **A scratch deployment**, not the rehearsal. The environment variable
  `SKALI_PRODUCTION_DEPLOYMENT` (by default `demo-production`) names it to `just deploy`,
  `just db-restore` and `just secrets-apply`. Its secrets are a copy of the rehearsal's.
- **Its own project and ApplicationSet in Argo CD**, made from `production.yaml`. `just argocd-up`
  is not run, as it also acts on the test environment and the rehearsal.
- **A lost deployment, not a lost cluster.** Only the namespace and its objects in Argo CD are
  removed; the cluster, its operators, Argo CD and the running backup storage stay.
  [With a cluster of its own](#losing-a-whole-cluster) the whole cluster is lost.
- **No waiting.** It asks Argo CD to look at git at once, and Postgres to close its log, so that it
  reaches the storage at once and not within five minutes.

#### Losing a whole cluster

```
just rehearsal-check --own-cluster
```

It runs the same steps in a k3d cluster of its own, `skali-rehearsal`, beside the shared one. It
needs your age key and Docker, but no cluster to start with. In step 6 it deletes that cluster with
`just cluster-down` and makes a new one with the steps under
[a cluster that is gone](#a-cluster-that-is-gone), `just argocd-up` included. In step 7 it only
reads the shared cluster: `skali-demo`, `skali-demo-production` and the shared backup storage are
as they were. At the end it removes the cluster, the git server, its backup storage with the
backups, its network and its folder, also after a step has failed.

It never uses or removes what it did not make. When the cluster `skali-rehearsal`, its git server,
its backup storage or that storage's volume, or its network is there, another run is going on, or one
was left behind, with `--keep` or by being killed. The run then changes nothing and prints the
commands that remove what is there. Run them only when no other run is going on.

It has its own of everything that the shared cluster has: the folder
`~/.local/share/skali-rehearsal`, with a certificate authority of its own, the storage
`skali-rehearsal-backup-storage`, and HTTPS on port 8443. With `--keep`, its Argo CD is at
<https://argocd.localhost:8443>, and the next `just rehearsal-check --own-cluster` refuses to start
and prints the commands that remove it all. What it does and says is in
`~/.local/share/skali/rehearsal-cluster.log`.

**What it costs.** A run took 16 minutes on a machine with 32 cores and 61 GB of memory that had
built the images before; a first run builds them from nothing and takes longer. Beside the shared
cluster there is a second one for that time, so Docker needs the memory and disk for both. It makes
two clusters one after the other, and each downloads its tools' images again.

What differs from production, besides the above, and unlike the run on the shared cluster:

- the deployment is that cluster's own `demo-production`, set up by `just argocd-up`;
- the releases' images are loaded into the new cluster again, where a real one pulls them from the
  registry;
- the address Argo CD reads the repo at is the git server's number in the cluster's network;
- port 8443, not 443;
- the backup storage's container stays up while the cluster is gone, as after `just cluster-down`,
  so it is not shown that a lost machine can be survived: the backups are on the same one.

**What a person still checks by hand:**

- a release made by CI and published on GitHub, and the version pull request there: its text, the
  approval and the merge;
- `just cluster-down` and the steps under [a cluster that is gone](#a-cluster-that-is-gone) on the
  shared cluster, and then `just try`;
- the age key from the password manager, on a machine that does not have it;
- Argo CD's page as it looks in a browser.

## The test environment

```
just argocd-up   install Argo CD, hand it the demo as the test environment, and set up the rehearsal
just try         make the test environment the latest main, built on this machine
just try 487 490 the same, with these pull requests on top
just try --recreate-database 487
                 the same, starting from an empty test database
```

Argo CD keeps what runs in the cluster equal to what a branch of this repo says
([ADR 0027](docs/adr/0027-argocd-and-releases.md)). Both commands are for skali's own demo; a
variant repo has no test environment yet.

**`just argocd-up`** takes over the deployment `skali-demo` that `just cluster-up` made, at the same
address and with its users, content and logins: nothing is uninstalled, and the database stays the
same one. It also works on a machine without a cluster or a demo, and is safe to run again. It
needs the right to push to the repo's remote. It also sets up [the rehearsal](#production-rehearsed) of
production.

From then on the demo is the **test environment**, which follows the branch `test`. `just cluster-up`
still starts the cluster and its shared tools, but leaves this deployment alone; every other
deployment it installs as before.

**`just try`** fetches the latest `main` of the remote, builds the images from it on this machine,
loads them into the cluster and pushes `test`: `main` and one commit that names the images. It ends
when Argo CD has deployed that commit and the address answers. It works in a clone of its own,
`~/.local/share/skali/test`, so your working copy and branch are not touched.

**Trying pull requests.** `just try 487` merges the pull request into the latest `main` and puts
that into the test environment; several numbers are merged in the order given and tried together.
The commit on `test` names them, so Argo CD's page shows what is being tried. `just try` without a
number goes back to plain `main`. It asks GitHub, or Gitea, about each pull request, and refuses,
leaving `test` as it was:

- a pull request that is closed, already merged or does not exist;
- one that comes from a fork, before any of its content is fetched: what is tried is built and run
  on your machine;
- one that conflicts with `main` or with those before it; the message names it and the files.

When the rollout fails or takes too long, `just try` names the part that failed. `just status demo`,
`just logs demo` and Argo CD's page show more; `test` then holds what was tried, so `just try` again,
for example without the numbers.

`test` is disposable: it is rebuilt and force-pushed every time, so never commit to it, and never
merge it into `main`.

**The test database** stays from one `just try` to the next, and skali does not start on one that
has a migration its build lacks, or one whose content has changed since it was applied. That happens
after trying a pull request that adds a migration and then leaving it out again, or after a branch
that you ran with `just cluster-up`. So before it pushes, `just try` compares the two, with or
without pull requests, and stops with the module and the version of each such migration, `test` left
as it was. A module that the new content does not have at all is no reason to stop: skali keeps its
data.

`--recreate-database` deletes the test environment's database, with everything in it, users and
content included, and no other database: Argo CD makes an empty one and skali is started again on it.
Nothing else makes `just try` delete data. The new database has no admin; create one with
`just cluster-run demo admin create --email <email>`.

**Argo CD's page** is at <https://argocd.localhost>, reachable from this machine only. Log in as
`admin`, with the password in `~/.local/share/skali/argocd-password`. There you see the test
environment's version, the commit of `test`, and its health. What is changed by hand in the cluster
is put back, and an object that `test` no longer has is removed. The database and its storage are
never removed by Argo CD, also when `test` no longer has them or the Application is deleted.

`just cluster-down` removes Argo CD with the rest of the cluster; the branch `test` stays.

**On Gitea.** The work on skali is on the Gitea of
[skali-factory](https://github.com/yanctab/skali-factory), on the developer's machine, and GitHub
gets what is published. `.skali.json` says so. Then:

- The test environment follows the branch `test` on Gitea. Argo CD reads it over SSH, with a key
  that can only read this repo. Make it once, in skali-factory, before `just argocd-up`:
  `just read-key skali skali`.
- [The rehearsal of production](#production-rehearsed) follows `main` on GitHub, as before.
- `just argocd-up` and `just try` put Gitea in the cluster's network, where only the cluster and
  this machine reach it.

## Releases

A merge that changes what runs becomes a release: the demo's two images in GHCR,
`ghcr.io/yanctab/skali-demo` and `skali-demo-site`, public, and a GitHub Release with its tag
([ADR 0027](docs/adr/0027-argocd-and-releases.md)). The release's file `images.yaml` names both
images by digest, and its text lists what is new. Only skali has releases; a variant repo has none
yet.

`main` gets to GitHub with `just sync skali skali` in skali-factory. It opens a pull request on
GitHub from the branch `candidate`, where CI checks it, and you merge it there. CI's job `release` then runs `just release` here, after the check
has passed on the push to `main`. Only that job may write packages and releases. It ends after the release:
production moves only when a person runs [`just deploy`](#another-release).

**Before a release that touches backups, restore or deploy**, run
[`just rehearsal-check`](#checking-backups-and-restore-from-end-to-end) on the `main` that
`just sync` brings to GitHub, and say in the sync pull request that it passed, and on which commit.
That is any change to the database's backups or restore, `just deploy`, `just db-restore`,
`just secrets-apply`, or the parts of the chart and of Argo CD that they use. Merging that pull
request makes the release, so the check comes before the merge.

- **Which commit.** The newest on `main` whose CI has passed, so several quick merges give one
  release, also when their CI runs finish in another order.
- **Whether.** The files are compared with those of the last release. A change to documentation,
  tests or [the version file](#production-rehearsed) only gives none (`*.md`, `docs/`, the licence,
  the tests, the selftest's scripts and `deploy/production/version.yaml`); any other path counts as
  something that runs.
- **The number** follows the types of the commits that change what runs: `fix` raises the last,
  `feat` the middle, and a breaking change (`!`, or a `BREAKING CHANGE:` line) the middle until 1.0,
  then the first. Any other commit raises the last. The first release is `v0.1.0`.
- **The steps** are decide, number, build, upload, check, tag and release, and a failed one stops
  the rest. The check fetches both images by digest without a login and starts them: the program
  migrates an empty database and answers on `/api/healthz`, and the site shows the start page.
- **A stopped run** is continued by running the job again ("Re-run failed jobs"), or by the next
  run: it makes no second number and no second release.

**Once, for the first release:** GitHub makes a new package private, so the check fails and says so;
nothing is tagged or released. Make both packages public on their settings pages, which the message
names, and run the job again.

## Production, rehearsed

Production is the environment that follows releases ([ADR 0027](docs/adr/0027-argocd-and-releases.md)).
Until there is a public server it is rehearsed in the local cluster: the deployment
`skali-demo-production` at <https://skali-demo-production.localhost>, with its own namespace,
database and users. It shares nothing with the test environment.

**It is updated by merging a pull request**, which a person opens with
[`just deploy`](#another-release). The release job makes the release and stops there. The pull
request comes from the branch `release/production` and changes one file,
`deploy/production/version.yaml`: the release by its tag, both images by digest, and the database's
name when it is not `database`. There is only
one. Its text lists what is new since the version production runs, and says at the top when there
are database migrations, since going back past them means restoring the database. **Merging it is
what deploys**, and gives no new release.

**Argo CD** looks at the file on `main` every few minutes and runs what it names, with the chart and
the other values (`deploy/production/values.yaml`) of that release's tag. So a change to a setting of
production takes a release, like a change of the code. Argo CD's page shows the version and its
health, and so does `just status demo-production`. Without a version file on `main` the rehearsal
waits, and that is no error. Argo CD never deletes it: not the deployment, when the file is gone or
cannot be read, and never the database.

`just argocd-up` sets it up. It has no users until you make one:
`just cluster-run demo-production admin create --email <email>`.

### Another release

`just deploy` without a version changes nothing. It shows the version production runs (or that
there is none yet), the latest release, how many releases lie between them, whether they bring
database migrations, and the command to run. While production has no version yet, it counts the
releases that production can run and names those from before `deploy/production/values.yaml`,
which it cannot.

`just deploy v0.3.0` opens the version pull request for any release, older or newer, the first one
too, or changes the one that is open. It changes only the version file, with the digests from that
release's `images.yaml`, and **merging it is what deploys**. A release made later leaves the pull
request as it is. A release from before `deploy/production/values.yaml` is refused,
and the oldest release that can be deployed is named.

Both work with your own login: `gh` must be logged in, and to open the pull request you must be
allowed to push to the repo's remote. To compare the migrations they run both program images with
Docker. They ask for no other token. Only skali has them.

`just deploy <version> --database <name>` also switches to a [restored database](#restoring): the
one pull request sets both. It looks in the local cluster, and opens nothing when the database is
not there, or has a migration that the version lacks or has with another content, or when the
release's chart does not know the database's name; it then names the oldest release that does.
Later version pull requests keep the name.

For an older release the pull request says that it goes back, and lists the changes that disappear.
It opens nothing, and says why, when:

- the release is older and a migration lies between it and what production runs: it names them. skali
  refuses a database with migrations it does not know, so going back past them takes a
  [restored database](#going-back-past-a-migration);
- the release is from before backups, which deploying it would switch off. `--without-backups`
  confirms that;
- there is no such release; it lists the latest ones;
- production already runs it.

## Running the tick

Work that is planned for a day, such as the calendar's syncs and the context module's crawl of
what is due, is done by `skali tick` and by nothing else: no worker runs in between. In a deployment
the chart runs it **every day at 05:00, `Europe/Stockholm`**, as the CronJob `tick`, with the same
image and database settings as `api`. A deployment sets another time or timezone in its values:

```yaml
tick:
  schedule: "0 5 * * *" # cron's five fields
  timeZone: Europe/Stockholm
```

`tick.timeZone` should match the timezone an admin sets in skali
([ADR 0030](docs/adr/0030-one-timezone.md)). The schedule stays the deployment's: the admin setting
does not change it.

Two scheduled ticks never overlap. A tick missed while the machine slept or the cluster was stopped
runs when it is back, once, however many days were missed. Before it runs, it waits for the
database, five minutes at most. A tick run by hand
(`just cluster-run <variant> tick`) is not one of them: it runs also while a scheduled one does.

A tick and a migration never run at once: `skali migrate` waits for the running ticks
([an update](#the-local-cluster) then keeps skali down), and a tick that starts while a migration
runs or waits exits non-zero without doing any work.

Without a cluster you run it yourself, with `just tick <variant>`. It needs `SKALI_DATABASE_URL` and
a migrated database, takes no `--as`, prints nothing on stdout and logs to stderr.

It exits with zero when every module's tick did its work, also when some of that work failed and
the module recorded it, such as a calendar that did not answer: look on the module's own pages for
that. It exits non-zero when it cannot start, or when a module's tick returned an error or
panicked; the other modules' ticks have run all the same.

A tick that exits non-zero is a failed job in the cluster and is not retried; what was due is taken
by the next day's tick. `just status` shows the last ticks and the log of one that failed.
To do more with them in the local cluster:

```
export KUBECONFIG=~/.local/share/skali/kubeconfig
kubectl -n skali-demo get jobs                                    STATUS says Failed
kubectl -n skali-demo logs job/<name>                             why
kubectl -n skali-demo create job --from=cronjob/tick tick-now     run the CronJob's tick at once
```

The cluster keeps the last failed job and the last three that completed.

Updating skali does not stop a tick that is still running on the old version: the update waits for
it, see [The local cluster](#the-local-cluster).

## The panel config

Each variant has a panel config, `panel-<variant>.json`, that says what
the panel holds and in which order. It names tiles by their id, which a
tile's code declares (`Tile::new("hello-admin")`); one tile folder may
declare several, so the folder's name is not enough.

```
just tiles demo         every tile of the build: id, title, description,
                        declared visibility and whether the config lists it
just tiles demo --json  the same for tools
just panel-init club    write a first panel-club.json
```

`just tiles` also works while the config is missing or does not fit the
build: it says so, with the problems, and lists the tiles. `just
panel-init` writes the file in the justfile's folder, with every tile of
the build in declaration order and a placeholder name; the variant builds
with it as it is. It never overwrites a file. `panel-skali.json` is used only when
no variant is given (`just dev`); it does not stand in for a variant
without its own file. Where there is no `panel-skali.json`, as in a
variant repo that has none, `just dev` uses the panel config of the
variant it serves. A build looks in the folder `just` was invoked
from, then in the justfile's folder, takes the first match, and stops if
there is none.

```json
{
  "name": "Example Club",
  "language": "sv",
  "header": { "label": "Members", "heading": "Welcome", "description": "…", "shown": true },
  "tiles": [{ "id": "hello" }],
  "sections": [{ "title": "Settings", "tiles": [{ "id": "hello-admin", "visibility": "hidden" }] }]
}
```

`tiles` are the tiles outside any section. `visibility` is `locked` or
`hidden`; without it the tile's own declaration applies. `name` is
required, and so are `shown` in a `header` and `title` and `tiles` in a
section; `language`, `header`, `tiles` and `sections` may be left out. The file says
nothing about users, groups or grants. A build stops, listing every
problem, on a file that is not valid JSON, has an unknown field, names a
tile that is not in the build or one twice, names a language skali does
not know, or has a blank section title.

`language` is the language the deployment starts in, `en` or `sv`; without
it that is English, until an admin chooses one on the General page
([ADR 0032](docs/adr/0032-interface-language.md)). The texts of the kit follow
it, and pages move over one at a time, so a Swedish panel is for now partly in
English.

A tile may be left out. `just build` and `just dev` name such tiles, and
the admin pages for users and groups mark them "Not on the
panel": the panel has no card for one, but access to it counts all the
same, so its pages and routes work for whoever was given it.

The config is built into the program, and `just describe <variant>
--json` shows it with the file it came from. The panel is drawn from it:
the name, the header, the sections and the order of the tiles. A tile it
does not list is not on the panel, for admins either; a tile without a
page is drawn only in the admin's edit view, where its access is set; a
section with nothing to show is left out; a blank name or header text counts as none,
and without a name the panel goes by skali's. Only whether a tile is on
(a listed tile starts on) and who may use it come from the database. An
admin switches a tile on or off, and says who may use it, in the panel's
edit view; `skali admin` can make the same changes. The layout and the texts are
not edited at runtime: a change of the config is a new build. What an
earlier version stored of them in the database is dropped by its
migrations.

## The example variants

This repo has three variants (ADR 0025):

| Variant | What it is for |
|---|---|
| `demo` | every tile in skali, to try everything in one place |
| `club` | the tiles of a typical sports club |
| `company` | the tiles of a typical company |

`club` and `company` are ordinary variants: nothing in skali behaves
differently because of them. A new tile goes into `demo`, which `just test`
checks, and into the examples it suits: into `variants/<name>.json` and
`panel-<name>.json`, and into `panel-skali.json` too.

A customer's repo starts from the closest example. With skali in place as
its submodule, copy the tile list and the panel config under the
customer's own name, then change the name, the texts and the tiles:

```
mkdir -p variants
cp skali/variants/club.json variants/<name>.json
cp skali/panel-club.json panel-<name>.json
```

From then on the files are the repo's own: a new version of skali neither
adds a tile to its build nor rearranges its panel. A variant file is JSON,
read with jq; one still in TOML (`variants/<name>.toml`, from before) is
refused with a message, and is rewritten by hand as `{ "tiles": [...] }`.

## How a build is put together

```
variants/demo.json          { "tiles": ["hello", "calendar", "context", "teams"] }
tiles/<id>/                 a tile: README.md (spec) + backend/ + frontend/
frontend/client             @skali/client, how the frontend talks to the server
frontend/kit                @skali/kit, the UI parts that pages share
frontend/ui                 the panel app
frontend/lint               ESLint and Prettier, and their configuration
frontend/smoke              the browser smoke test (Playwright)
backend/crates/crawling     shared crawling code a tile may choose to use
backend/crates/server       the skali program as a library
```

`just build demo` reads the variant file, finds each tile and the panel
config, generates a small `main` under `.skali/` that hands them to the
server library, and builds it. A tile that is not listed is not in the program at all.
It is compiled in `target/` (or `CARGO_TARGET_DIR`), and the finished program is linked to
`target/variant/demo/debug/skali`.
The frontend is built next to it, into `target/variant/demo/frontend`, with the pages of the
variant's tiles, listed in `.skali/pages/demo.ts`.

A variant repo works the same way, with skali as a submodule:

```
skali/                  this repo, pinned to a version
variants/<name>.json    generic tiles from skali/tiles/ plus the repo's own
panel-<name>.json       the panel config of each variant
tiles/<id>/             tiles that exist only for this customer
justfile                import 'skali/skali.just'
```

The pnpm workspace is the repo being built: a generator writes its
`pnpm-workspace.yaml`, which a variant repo adds to `.gitignore` next to
`target/`, `.skali/` and `node_modules/`; it commits `pnpm-lock.yaml`.
skali commits its own `pnpm-workspace.yaml` and a root `package.json`, so
that Dependabot finds its packages; a variant repo needs neither committed.

A tile id may exist in only one of the two places; a clash stops the
build.

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
