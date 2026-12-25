# ADR 0025: Example variants, shared tiles, and where a tile lives

- Status: Accepted
- Date: 2026-12-24
- Changes: ADR 0010 (§4: the skali repo has more variants than the demo), ADR 0003 (what a new
  project starts from; where a tile starts and when it moves). See "Edits made in other documents"
  at the end.
- Revised by: ADR 0029 (one test variant is built and checked in full; the others get the
  light checks)

## Context

- skali will get many more tiles, and different kinds of organizations need different sets of
  them. A club and a company share some tiles and differ in most.
- A build has only the tiles its variant lists (ADR 0010 §4), so many tiles in skali do not make a
  customer's build larger. What is missing is a way to see a typical set: the skali repo has only
  the demo, which has everything.
- A new customer repo has no example to start from that is close to its kind of organization.
- ADR 0003 and `vision.md` describe domain tiles, such as a match calendar, as built per project.
  In practice `games` was built in skali, where one change can cover the tile and the platform
  while both are still taking shape. No rule says which tiles belong there.

## Decision

### 1. The skali repo has example variants

- Beside the demo, the skali repo may hold **example variants** for typical, neutral kinds of
  organizations. It still names no customer (ADR 0003).
- The first ones:

  | Variant | Modules |
  |---|---|
  | `club` | `games`, `context` |
  | `company` | `context` |
  | `demo` | every module in the repo, including the `hello` example |

- An example variant is an **ordinary variant**: a tile list and a panel config. The kind of
  organization is not a concept in the build, the module contract or the running program, and no
  tile behaves differently because of it.
- A tile can be in several variants. The folders under `tiles/` stay flat; the variants do the
  grouping.
- The demo has every tile, and the tests check that it does, so no tile escapes the variant checks.

### 2. A customer repo starts from an example and owns its files

- A customer repo copies the tile list and the panel config of the closest example. From then on
  they are its own.
- An update of skali therefore never adds a tile to a customer's build or rearranges its panel.

### 3. When a tile is shared

- A tile is shared when the kinds of organizations do **the same job** with it. Small differences
  are settings of the tile. Otherwise they are separate tiles.
- Example: booking a pitch and booking a meeting room can be one tile with settings. Asking to move
  a game and reporting time are two tiles.
- Tiles do not inherit from each other. Code that two modules need becomes shared code by the rule
  of ADR 0012 §3.

### 4. Where a tile lives

- A **generic** tile starts in skali, also when only one kind of organization needs it.
- A tile that holds anything **customer-specific or confidential** starts in the customer's private
  repo: names, texts, addresses or business rules. skali is public, and moving a tile out later
  does not remove it from the git history.
- A tile **moves out** of skali when only one customer uses it and it has no value as a generic
  tile. A tile in a customer repo can still move to skali when it turns out to be useful elsewhere
  (ADR 0003).
- A tile that moves **keeps its id**, because its database schema, permissions and grants follow
  the id. Its references to skali's parts are adjusted to the new place.

## Considered and not chosen

**A type or pack.** A variant would name a type, such as `club`, and list only what it adds or
leaves out. Each customer has its own panel config anyway, and that already names its tiles. A type
would save one short list and add rules for combining lists. It is taken up again if several
customer repos keep making the same change to theirs.

## Consequences

- Positive: skali can be run the way a club or a company would have it.
- Positive: a customer repo starts from something that works, with no new concept to learn.
- Negative: every variant is built and checked by the tests, so the full run takes longer
  (revised by ADR 0029: only the test variant in full, the others with the light checks).
- Negative: a tile that is added to an example does not reach the customer repos that started from
  it. Each adds the tile itself.
- Negative: the `context` module has two sources, the crawler of a club service's website and files
  that an admin uploads (ADR 0023). A company can use the uploads but also sees a tab for the club
  service. This is accepted until a company needs a source of its own.

## Edits made in other documents

- ADR 0010: header line; notes in §4 where the demo is the only variant.
- ADR 0003: header line; notes on tiles that exist for one project, on the demo as the starting
  point, on the layout and on where a tile lives.
- `vision.md`: domain tiles may be in skali when they are generic; a new customer repo starts from
  an example variant.
