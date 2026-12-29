# ADR 0028: Shared crawling code that a tile may choose to use

- Status: Accepted
- Date: 2026-12-25
- Changes: ADR 0005 (§1: which shared crates; §10: the fetch and the `robots.txt` reader are
  shared), ADR 0010 (§5: what the two crawlers share), ADR 0012 (§3: the first shared code),
  ADR 0018 (§6: the crates a module depends on). See "Edits made in other documents" at the end.
- Revised by: ADR 0036 (§1: a tile may also depend on another module's offer crate)

## Context

- The `context` module fetches a website under rules of its own making. Its HTTP fetch and its
  reader of `robots.txt` are in the module's own code, as ADR 0012 §3 says for what one module
  needs.
- The `teams` module reads the same kind of website and needs both. It is the second module to
  need them, so by ADR 0012 §3 they move into shared code that a module chooses to use, through a
  decision record.
- The documents disagree about what a tile may depend on. ADR 0005 §1 says
  "`skali-module-api` (and opt-in shared crates)". ADR 0018 §6 and `AGENTS.md` say that
  `skali-module-api` is the only one.
- Two copies of the rules of `robots.txt` would drift apart, and a fault in one copy would be
  mended in one module only.

## Decision

### 1. A tile may depend on shared crates

**ADR 0005 §1 holds.** A tile depends on `skali-module-api` and, if it wants them, on skali's
**shared crates**. ADR 0018 §6 and `AGENTS.md` are corrected.

- The shared crates are the ones a decision record names as such. `AGENTS.md` lists them. Today
  there is one, `skali-crawling`.
- `skali-testing` stays what it is, a development dependency for a tile's tests. The server crate
  and other tiles stay out of reach.
- Third-party crates are as before (ADR 0018 §6).

### 2. `skali-crawling`

The code goes into a crate of its own, `backend/crates/crawling`, named `skali-crawling`. It holds
what is in `fetch.rs` and `robots.rs` of `tiles/context/backend/src/` today, with their tests:

- **The fetch of one address**, with the User-Agent that the module gives and a limit of 30 seconds
  for one answer. It gives the page's text, "there is no such page" (404 or 410), "the page is
  elsewhere" with where to, or a fixed text that says why there is no answer.
- **The reader of `robots.txt`**: the rules for `User-agent: *`, whether a path may be fetched, and
  the matching of a path against a pattern, which `context` also uses for its own patterns.

### 3. The fetch reports a redirect and never follows one

The fetch answers "the page is elsewhere" and where to. It never asks for that address by itself,
and has no setting that makes it. The crate makes the HTTP client and keeps it in a type of its
own, so that a module cannot hand it one that follows redirects.

The module decides what a redirect means. It asks for the new address with a new fetch, after its
own checks, or not at all:

- `context` keeps its rules: a redirect is remembered, and the page it leads to is fetched if it is
  one to crawl.
- `teams` follows a few, for the list address that the admin entered and no other, and only on the
  same website.

### 4. What stays in each module

Each module writes its own crawl:

- which pages it asks for, and how links are read
- asking for `robots.txt`, what it means that it cannot be read, and asking the reader before each
  page
- the pause between two requests
- what a redirect means
- the User-Agent, its settings, its run, its history of runs and its lock
- what it takes from a page and what it stores

`teams` writes its own and takes nothing else from `context`.

The calendar fetch of `games` stays in `games`. It reads one feed under other rules: `https` only,
it follows redirects, and it must not tell the address, which can carry a key.

### 5. How a tile depends on a shared crate

- The tile lists it under `[dependencies]` in its `Cargo.toml`, by path, as it does
  `skali-module-api`: `skali-crawling = { path = "../../../backend/crates/crawling" }`. A tile in
  a variant repo takes the path into the `skali/` submodule.
- It is **not part of the module contract** of ADR 0012 §2. `skali-module-api` does not depend on
  it or re-export it, and a new tile does not get it.
- A variant without a tile that lists it does not build it.

### 6. What later shared code needs

A later piece of shared code, a new crate or an addition to one, needs all of this:

- **Two modules need the same thing** (ADR 0012 §3). One module and a guess about the next is not
  enough.
- **A decision record of its own**, which says what moves and what stays.
- **It knows no module.** It depends on no tile and not on the server crate, has no tables,
  permissions or settings, and starts no work of its own.

## Example

Example Club's website answers the address of its team list with a redirect to another path on the
same site. `teams` uses `skali-crawling` to fetch the address, gets "the page is elsewhere",
checks that the new path is on the same website and allowed by `robots.txt`, waits, and fetches it.
If one team's own page redirects, `teams` does not follow it: the page counts as one that could not
be read. `context`, crawling the same site, remembers the redirect and fetches the new page if it
is one to crawl.

## Consequences

- Positive: the rules of `robots.txt` and the refusal to follow a redirect are in one place, with
  one set of tests.
- Positive: each crawl stays free to have its own rules, and neither can change the other's by
  accident.
- Positive: the documents say the same about what a tile may depend on.
- Negative: the two crawls solve the pause, the lock and the run each in their own way.
- Negative: a change to `skali-crawling` can change two modules, so both modules' tests have to run.
- Negative: a tile can still make an HTTP client of its own. The crate's rules hold for what goes
  through the crate.
- Negative: the fetch limits the time of an answer and not its size, as today.

## Edits made in other documents (2026-12-25)

- `AGENTS.md`: the layout lists the crate; the rule on what a tile depends on allows shared crates.
- ADR 0005: header line; §1 and §10 marked "revised by ADR 0028".
- ADR 0010: header line; §5 marked "revised by ADR 0028".
- ADR 0012: header line.
- ADR 0018: header line; §6 marked "revised by ADR 0028".

No code is moved with this record. The move, which also gives the new crate the same debug
information in a variant build as skali's other crates (`scripts/variant-app.sh`), is a change of
its own. It does not change what `context` does.
