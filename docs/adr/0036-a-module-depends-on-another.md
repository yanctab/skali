# ADR 0036: A module may need another one, and calls what it offers

- Status: Accepted
- Date: 2026-12-29
- Changes: ADR 0012 (§2: the contract also holds what a module needs and offers, and
  the context calls it; §7: how, which was left to this record), ADR 0028 (§1: a tile may also
  depend on another module's offer crate), ADR 0005 (§1) and ADR 0018 (§6) the same way

## Context

- The Game schedule is to find the games a coach cannot be at (PRD F9, "Game clashes and new game
  times"). The games are in `calendar`; the teams and their coaches are in `teams`.
- ADR 0012 §7: a module never reads another module's tables. The second module calls functions that
  the owner of the data offers, and "how a module declares that it needs another one is decided
  then, in its own decision record". This is that record.
- A variant is a list of tiles (ADR 0025), and the program of a variant depends on those tiles'
  crates only. A tile depends on `skali-module-api` and skali's shared crates, never on another tile
  (ADR 0028 §1).
- The PRD has settled that `calendar` requires `teams`: a build without `teams` has no `calendar`.

## Options

### How `calendar` reaches the function

- **A. `calendar` depends on the crate `tile-teams`** and calls a public function of it. Least
  code, and checked by the compiler. But `calendar` compiles all of `teams`, can call anything that
  `teams` happens to make public, and a build then holds the code of `teams` even when the variant
  does not list it.
- **B. An offer crate (recommended).** `teams` has a second, small crate with only the types of what
  it offers. Both modules depend on it, neither on the other. `teams` hands the function to skali in
  its descriptor, `calendar` asks skali for it. Checked by the compiler, and the crate is the whole
  surface between the two. It costs one crate and a little machinery in `skali-module-api`.
- **C. By name and untyped.** `teams` registers `"teams.roster"` and `calendar` gets JSON back. No
  new crate, but a renamed field fails only when the code runs, and both sides write the types.
- **D. In the contract**, as `ctx.teams()` with the types in `skali-module-api`. Simple to call, but
  puts teams and coaches into the contract that every tile depends on, which ADR 0012 keeps small,
  and no variant repo could offer something of its own.

### Where a missing module is refused

- **E. By the program, from the descriptor (recommended).** One place says what is needed, and the
  check is beside the others that every start runs. The message comes after the compile.
- **F. Also by the build script**, before the compile, from a list in the tile's `Cargo.toml`. Fails
  in seconds, but the need is written twice and the two can disagree.
- **G. skali adds the needed module** to the build by itself. The variant file then no longer says
  what a build holds (ADR 0025).

## Decision

B and E, as the developer decided on 2026-12-29. Coach names are not shown to a visitor (§5).

### 1. The offer crate

- A module that offers something has a crate in `tiles/<id>/api/`, named `tile-<id>-api`. It holds
  the name of each offer, the types of its answer and nothing else: no queries, no tables, no
  routes. It depends on `skali-module-api` and on no tile.
- A module may depend on the offer crate of another module, by path, as it does on
  `skali-module-api`. It still may not depend on the other module's own crate.
- A tile of a variant repo can offer in the same way, and can need what a skali tile offers. A skali
  tile cannot need a variant's tile.

### 2. Declaring the need and the offer

Both are in the descriptor. The names below show the shape; the code may settle them.

```rust
// tiles/teams/api
pub struct Roster;
impl Offer for Roster {
    const NAME: &'static str = "teams.roster"; // <module id>.<offer>
    type Answer = Vec<Team>;
}

// teams
Module::new("teams").offers(Roster, roster) // async fn roster(db: PgPool) -> Result<Vec<Team>, sqlx::Error>

// calendar
Module::new("calendar").needs(Roster)
```

- A need is of an offer, not of a module; the module is the first part of the offer's name.
- A need is not optional. There is no "use it if it is there": that would be another decision.
- `skali describe` lists each module's `needs` and `offers` by name.

### 3. What the build says when the module is missing

The set of tiles is refused, as for any other mistake in it, when a module needs an offer that no
module of the build has, and when a module offers a name that does not start with its own id. The
message names both sides and says what to do:

```
invalid tile set: calendar needs teams.roster, and the module teams is not in this build:
add "teams" to the variant's tiles, or take out "calendar"
```

- `skali describe`, and every other command of the program, ends with this message and a non-zero
  exit code, so a deployment of such a build does not start.
- `just describe <variant>` fails with it. So do `just tiles` and `just panel-init`, whose listing
  program checks the set too.
- `just build <variant>` fails with it: the build script runs the check on the program it has just
  compiled, also with `--program-only`, and reports nothing as built.
- `calendar` is never built without `teams`, and `teams` is not added on its own.

### 4. The call at run time

```rust
let teams: Vec<Team> = ctx.ask(Roster).await?;
```

- When it starts, skali takes the offers of all modules and gives them to each context, so the call
  works in routes, commands, MCP tools and the tick.
- A module can ask only for what it has declared with `needs`; anything else is an error.
- The offering module's function gets the database pool and nothing of the asking module: not its
  actor, its permission check or its audit log. It reads its own tables and nothing else.
- An offer only reads. A module that is to change another module's data needs a new decision.
- The call checks no permission. **The asking module's route or tool decides who sees what it got**
  (ADR 0012 §7). Whether the other module's tiles are on, or granted to the caller, changes nothing.

### 5. What `teams.roster` gives

The active teams, manual ones included, delisted and removed ones not, in the order of
`GET /teams`:

```rust
pub struct Team {
    pub id: i64,                 // stays when the name changes
    pub name: String,
    pub group: String,           // empty when there is none
    pub coaches: Vec<Coach>,
}

pub struct Coach {
    pub name: String,            // empty when the linked user's name is the coach's (ADR 0016)
    pub user: Option<UserId>,    // the linked skali user, none until linked
}
```

- No practices, no coach roles, no coach ids (a sync gives a coach a new one) and nothing about an
  account but its id.
- `calendar` may store a team's `id`, as in the pairing of a calendar team with a team. There is no
  key between the two schemas, so an id that is no longer in the answer counts as unpaired.
- A user id is not for the public: no public answer of `calendar`, page or MCP, holds one.
- **Coach names never reach a visitor**, someone who is not logged in. `calendar` enforces it: when
  the actor of a route, page or MCP tool is not logged in, it leaves the coaches out of its answer.
  It may still say that a game clashes, but not who causes the clash. To a logged-in person who may
  see what `calendar` shows them in, coaches are shown even if the `teams` tile is not granted to
  them.
- The roster itself stays a plain read and checks nothing (§4): it has no actor to check, and the
  one module that serves the answer is the one that knows who reads it.

### 6. Tests

A test of the asking module gives the answer itself, through `skali-testing`, with no second module
and none of its tables:

```rust
let app = TestApp::with_offer(crate::module(), Roster, vec![team]).await;
```

The offering module tests its function as it tests its routes. The offer crate's types keep the two
in step.

## Decided by the developer

On 2026-12-29:

- B and E: an offer crate, and the program refuses a tile set where a need has no offer.
- Coach names never reach a visitor (§5). `calendar` enforces it, and the roster stays a plain read.
- A visitor does see that a game clashes, without the name of who causes it.
- What `teams.roster` gives (§5), a variant with `calendar` and without `teams` no longer building,
  needs that are never optional, and offers that only read: as proposed.

## Example

Example Club's variant lists `calendar` and `teams`. A coach who is logged in opens the Game
schedule. The route of `calendar` checks `calendar.games.read`, reads its games, asks
`teams.roster`, finds that one person coaches two teams that play at the same time, and marks both
games. The answer holds the coach's name, not their user id. A visitor sees the same games marked,
without the name. Another variant lists `calendar` and not `teams`: `just build` ends with the
message of §3.

## Consequences

- Positive: what one module knows of another is a few types in one place, and the compiler checks
  both sides.
- Positive: `teams` can change its tables and its code freely while the offer crate stands.
- Positive: `describe` shows which modules hang together.
- Negative: a variant with `calendar` and without `teams` stops building when its repo takes the
  skali that has this, and has to add `teams`. A club that wants only a calendar gets the teams
  module too; its tiles are for admins until someone grants them.
- Negative: an offer crate is a public promise. A change to it changes every module that needs it.
- Negative: a missing module is found only after the compile.
- Negative: the compiler does not see a missing offer. The check of §3 does, at every start.

## Not decided here

- How a page or function of the platform offers something of a module, such as choosing a user's
  teams on the page for users. This record is about one module and another.
- Links to users in `teams`, and users without an email address. Until the links exist, every
  `Coach` has no user.

## When accepted

No code comes with this record. The first slice that offers `teams.roster` builds it: the trait and
the descriptor in `skali-module-api`, the check in the server, the context, `describe`,
`skali-testing`, `tiles/teams/api`, its line in the members of the root `Cargo.toml`, and the check
in `scripts/build.sh`. It also updates the rule on what a tile depends on in `AGENTS.md`, the header
lines of ADR 0005, ADR 0018 and ADR 0028, and the READMEs of `teams` and `calendar`.
