# ADR 0018: A module has commands and a tick, and can write to the audit log

- Status: Accepted
- Date: 2026-12-23
- Changes: ADR 0012 (§2 and §3: what the contract holds), ADR 0005 (§1, §4, §5, §9 and §13:
  commands, the tick, the system as actor, audit). See "Edits made in other documents" at the end.
- Revised by: ADR 0028 (§6: a module may also depend on skali's shared crates)
- Revised by: ADR 0030 (§2: the tick's schedule stays a deployment value, and the tick has skali's
  timezone)
- Revised by: ADR 0031 (§6: mail is skali's, sent through the contract; §1: `mail` is a reserved
  name)
- Revised by: ADR 0033 (§1: `secret-key` is a reserved name)
- Revised by: ADR 0036 (§6: a module may also depend on another module's offer crate)

## Context

- ADR 0012 keeps the contract to the descriptor, routes and a small context. It leaves commands
  and background work to each module, and leaves open how background work is started until a
  module needs it.
- The `games` module is that module. It imports a season's games from a source. It needs commands
  for a developer to run the import step by step, and it needs to run the import on planned dates
  without anyone pressing a button.
- A module cannot do this alone. The program's command line belongs to skali, and so do the
  question of who is acting and the audit log.
- ADR 0005 §9 plans a full job framework: cron schedules, retries and recorded runs. One module
  with a few planned dates does not need it.

## Decision

### 1. A module declares commands

- A module may declare **commands**, written with clap. skali mounts them as
  `skali <module-id> ...`, for example `skali games sync HT-27`. `skali-module-api` re-exports
  clap, as it does axum and sqlx.
- **Each command names one of the module's permissions**, as a route does, and cannot be declared
  without one. skali checks it before the command runs. The command may check further actions,
  as a handler does.
- A command runs **as a user, given with `--as <email>`**. `--as` is required. An email with no
  active account is refused. No command runs as the system.
- A command calls the same functions as the routes and gets the same context. The permission check
  is the same one: the tile has to be turned on and granted to that user, and the action's own
  rule has to hold. An admin may do everything.
- **A module id may not equal the name of a platform command**, such as `serve`, `migrate`,
  `admin`, `tick` or `help`. A build with such a module does not start, like any other fault in
  its set of modules.
  (Revised by ADR 0031: `mail` is such a name, for `skali mail test`.)
  (Revised by ADR 0033: `secret-key` is such a name, for `skali secret-key new`.)
- **Nor may it equal the first part of the platform's own audit action names**, such as `theme`
  or `tile` (§4), so that a module's entries cannot look like the platform's.
- Results go to stdout and logs to stderr (ADR 0009 §3). A refused or failed command ends with a
  non-zero exit code.

### 2. A module may declare one tick function

- A module may declare **one tick function**.
- **`skali tick`** calls each declared tick function once, one after the other, as the system, and
  ends. It takes no `--as`. It needs a migrated database, like `skali serve`.
- It is called whether the module's tiles are turned on or off.
- **The module decides what is due.** skali stores no schedules, keeps no record of runs and does
  not retry. A module that needs planned dates, a history of runs or "never two at once" keeps
  them itself.
- **There is no long-lived worker.** Nothing runs between two ticks. ADR 0001 and ADR 0008 plan a
  `skali worker` process for scheduled jobs; no module needs one.
- **Running `skali tick` daily in the cluster belongs to the deployment work**, not to the PRD of
  the `games` module. Until then it is run by hand.
  (Revised by ADR 0030: the schedule and the timezone it is read in stay values of the deployment,
  which should match the timezone an admin sets. The tick's context gives the admin's timezone.)

### 3. The system is an actor

- The context gets a new actor, **`Actor::System`**. Only `skali tick` makes it: no request and no
  command can be the system.
- **The system may do every action of the module whose tick is running, and nothing else.** A
  scoped action passes for every scope. An action the module has not declared is refused.
- The system is not a user. It has no user id, no email and no groups, so a module that stores who
  did something has to allow for none.

### 4. A module can write to the audit log

- The context gets an **audit call**. The module gives the **action**, the **target** (a kind and
  an id, or none) and the **details**.
- skali fills in the **actor** and the **address**. The actor is the user or the system. A command
  and the tick have no address.
- **Action names start with the module id**, for example `games.season.created`. The call refuses
  any other name, so a module cannot write an entry that looks like the platform's own or another
  module's.
- **Neither the details nor the target ever hold an email or a person's name** (ADR 0016 §6). A
  user is named by id.
- skali writes no entry for a module by itself. The module calls this for what it wants on record;
  a person's writes are (ADR 0002), while what its tick does it may keep in its own run history
  instead. The entry is written by the call, not inside a transaction of the module.

### 5. The exit code of `skali tick`

- A tick function returns success or an error.
- **A failure that the module records itself is not an error.** A sync whose source does not
  answer is logged as a failed run by the module, which returns success.
- When a tick function returns an error, skali logs it, **runs the other modules' functions**, and
  then ends with a **non-zero** exit code.
- In every other case the exit code is zero. When the tick cannot start at all, for example with
  no database, it is non-zero.

### 6. What stays the module's own

- **Settings and files** stay the module's own, as do schedules, run history and outgoing
  HTTP (ADR 0012 §3).
  (Revised by ADR 0031: mail is not the module's own. skali has one mail sender, and a module
  sends through `ctx.mail().send(..)`.)
- `skali-module-api` is the only **skali** crate a module depends on. A module **may use
  third-party crates** for what it brings itself, such as an HTTP client.
  (Revised by ADR 0028: it may also depend on skali's shared crates.)

## Example

A club has the `games` module, with an autumn season `HT-27` that is planned to sync today. At the
daily tick the module finds the season due and fetches it as the system. The source does not
answer. The module marks the run as failed and returns success, so `skali tick` ends with zero; the
office sees the failed run on the sync tile, and the next tick tries again. Ann, who has been given
that tile, can also run `skali games sync HT-27 --as ann@club.example`. Bob, who only sees the
games, is refused the same command.

## Consequences

- Positive: work can be debugged from the command line and scheduled, with one permission check
  and one audit log for every entry point.
- Positive: one short command is all a deployment has to run; there is no queue or worker to watch.
- Positive: the contract grows by four small things: commands, the tick, one actor and one audit
  call.
- Negative: work planned for a day happens at the next tick, not at a time of its own.
- Negative: a failure that a module records does not show in the exit code, so whoever watches the
  tick does not see it there.
- Negative: two ticks that overlap both call every module; a module has to guard its own work.
- Negative: `--as` asks for no password. Whoever can run the program against the database can act
  as any user, as with `skali admin`.
- Negative: a new platform command can clash with the id of a module that is already deployed, and
  a module id never changes.

## Edits made in other documents (2026-12-23)

- ADR 0012: header line; §2 also holds commands, the tick function and the audit call; §3 no longer
  lists command-line commands, says how background work is started and allows third-party crates;
  the note on ADR 0005 §4 and §9 in its own list of edits.
- ADR 0005: header line.

## Edits made in other documents (2026-12-26)

- By ADR 0031, in this record: header line; note in §1 that `mail` is a reserved name; mail taken
  out of §6.

## Edits made in other documents (2026-12-27)

- By ADR 0033, in this record: header line; note in §1 that `secret-key` is a reserved name.
