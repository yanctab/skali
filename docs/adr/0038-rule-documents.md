# ADR 0038: Rule documents, how they are enforced, and the customer pack

- Status: Accepted
- Date: 2026-12-29

## Context

- skali's rules on security and data are spread over decision records: ADR 0002 for login,
  passwords and sessions, ADR 0009 for logging, ADR 0016 and 0037 for deleting an account,
  ADR 0035 for secrets and backups. No one place says how skali handles them today.
- A coding agent has no short list of rules for the area it works in. A rule it misses is found in
  review, if at all.
- The developer cannot see which rules hold, which are only promises and which a test checks.
- A customer, such as the board of a club, must know what happens to its members' data, and there
  is nothing to hand it.
- PRD F12 writes five rule documents and the tooling around them. This record is what its later
  stories build on. It changes nothing in earlier records.

## Decision

### 1. Five rule documents; the decision records stay the authority

- The documents are in `docs/rules/`, in English:

| Document | What it covers | Id prefix |
|---|---|---|
| `passwords.md` | how passwords are chosen, stored, reset and protected against guessing | `PW-` |
| `input.md` | how input is kept from injecting code or instructions | `IN-` |
| `login-and-access.md` | who can sign in, for how long, and what each may see and do | `AC-` |
| `data.md` | what skali stores, how it is processed and when it is deleted | `DATA-` |
| `threats.md` | the threat map (§7) | `TH-` |

- **A rule document never decides anything itself.** It sums up how things are now. The decision
  records stay the authority and give the reasons.
- A new rule needs a decision record, or one that already covers it.
- A pull request that changes a rule, by a new record, changes the rule document too.

### 2. The format of a rule

A rule is one paragraph under the heading `## Rules`: its id, **one sentence** that says what is
required, how it is enforced, and the record it comes from.

```markdown
## Rules

PW-3: Passwords are stored only as argon2id hashes.
Enforced by: test pw_3_hash_is_argon2id. (ADR 0002)
```

- The id is the document's prefix and a number. **An id is never used again.** A rule that is
  dropped leaves one line under `## Retired`, such as `PW-4: retired, ADR 0040.`
- `Enforced by:` names one or more of these, with `;` between them:

| Form | Meaning |
|---|---|
| `test <name>` | a test, by its name; a name with spaces is in double quotes |
| `lint <name>` | a lint rule, or a check that `just lint` runs |
| `contract check <what it refuses>` | a check skali makes of a module when it is built or started |
| `review` | no program checks it; a person or an agent reads the code |

- **A rule states what skali requires now.** If the code does not meet it yet, the line is
  `Enforced by: not yet: story #N` and nothing else. The one who writes the rule files that story.
  If only a part is met, the part that is not becomes a rule of its own.
- **Planned features are not rules.** Passkeys, TOTP, BankID and the like are listed in a section
  `## Planned` at the end of the document, without ids.
- **Who writes a document does not fix code.** A gap becomes a story. A new test or lint rule that a
  rule calls for is a story too.

### 3. How lint finds a test

- A test that enforces a rule **has the rule's id in its name**, in small letters with underscores:
  `pw_3_hash_is_argon2id`. A test of two rules has both ids. To give an existing test such a name
  changes no behaviour, so the writer of a rule document may do it.
- `just lint` finds `test <name>` if one of these is in the source:

| Kind | What is searched for | Where |
|---|---|---|
| Rust | `fn <name>` | `.rs` files |
| TypeScript | `test("<name>"` or `it("<name>"`, also with a line break after `(` | `.ts` and `.tsx` files |
| selftest check | `check "<name>"` or `refuses "<name>"` | `scripts/selftest*.sh` |

- The whole name must match. Build output and installed packages are not searched.
- In skali the search is in skali. In a variant repo it is in the variant repo **and** in its
  `skali/` submodule.
- This is a search of text. It does not show that the test runs, passes or tests the rule. The tests
  themselves run in `just test` and `just selftest`, and rules-review looks at the rest (§8).

### 4. Four layers of enforcement

1. **Mechanical checks:** tests, lint rules and contract checks.
2. **The `Enforced by` line, checked by `just lint`:** every rule has an id and such a line, no id
   is used twice (also among retired rules and threats), and every test named exists. Lint does not
   look up the names after `lint` and `contract check`.
3. **The pr-reviewer** of the skali plugin checks each diff against `docs/rules/` and cites rule ids
   in what it finds.
4. **The `/skali:rules-review` skill** (§8) looks at the whole project, or at a plan.

`AGENTS.md` gets one line for each area that names the document to read before work there.

### 5. A Data section in every tile's README

- Every tile's `README.md`, skali's and a variant's own, has a section `## Data` with these four
  lines, each at the start of a paragraph:

```markdown
## Data

**Stored:** what the tile keeps, and where.

**Personal data:** which of it is about a person, or "none".

**Why:** what it is kept for.

**Deleted:** when it goes, and what happens when an account is deleted (ADR 0016 §6).
```

- More may follow them, such as the tables of the tile's schema.
- A tile that stores nothing writes "nothing" on the first line and "none" on the second.
- The module contract does not change (ADR 0012), and `describe` does not report the section.
- Lint first checks only that the heading is there. A later story adds the four lines.

### 6. A variant adds rules of its own

- A variant repo keeps them in its own `docs/rules/`, in documents with the same names, only those
  it needs.
- Its ids have `V-` before the area: `V-PW-`, `V-IN-`, `V-AC-`, `V-DATA-`, `V-TH-`. Its tests are
  named the same way, such as `v_data_1_...`.
- The format is the same. A variant rule names a record of the variant or of skali.
- A variant **adds** rules. It does not change or drop one of skali's.
- The same lint checks them, with skali's rules from the submodule. rules-review and the pack read
  both.

### 7. The threat map

- `threats.md` is in plain language that a club board can read, not a formal method.
- It names the **assets** (member data, accounts and sessions, admin access, context documents,
  secrets, backups), the **actors** (an anonymous visitor, a member who goes beyond their access, an
  admin who makes a mistake, an LLM client over MCP, a crawled or uploaded document with planted
  instructions, a coding agent or a dependency, whoever runs the server) and the **entry points**
  (the panel's HTTP API, MCP, uploads, the crawler, mail, the CLI and commands, git and Argo CD, the
  machine).
- Each threat is under its own heading with its id, `### TH-1: ...`, and says what can happen, how
  likely it is and how bad (low, medium or high), the ids of the rules that reduce it, and the risk
  that is left.
- STRIDE is only a checklist for the writer. It is not shown in the document.
- A threat without a rule becomes a new rule (with a record if it decides something) or an
  **accepted risk, written as such**.
- It is written last, after the other four documents.

### 8. rules-review

A skill in the skali-dev plugin, whose source is the repo `skali-claude-plugin`. It reads skali's
rules and, in a variant, the variant's.

- **Project mode.** For each rule that names a test or a lint rule, the check must exist and pass. A
  rule with a contract check or `review` it looks into itself. A rule marked `not yet` is reported
  as broken, with its story. It writes a dated report that says of each rule **holds, broken or
  can't tell**, with file and line as evidence. It **files nothing**: the developer picks what
  becomes a story.
- **The report is never committed.** It lists broken security rules with file and line, and skali's
  `main` goes to GitHub. It is `.skali/rules-reviews/<YYYY-MM-DD>.md` in the checkout it was run
  in. `.skali/` is already ignored by git, in skali and in a variant repo, and `just clean` leaves
  it alone, so the report stays until the next run. A second run on the same day replaces it.
  Lint does not read reports as rules.
- **PRD mode.** The planning session runs it on `./prd.md` before `new-prd`. Each finding goes back
  into the interview, and the plan changes or gets a story for a record that changes the rule. The
  PRD is filed only when no finding is open.

### 9. The customer pack

`just rules-pack <variant>` builds one Markdown document, and from it a PDF with pandoc and typst:

- skali's rules and the variant's additions,
- the facts of the build from `just describe <variant> --json` (tiles, permissions), with each
  tile's Data section,
- the latest rules-review report in `.skali/rules-reviews/` of the checkout, with its date. With
  no report there, the pack says that none was made.

The pack is written to `target/rules-pack/`, which git ignores too, since it holds the report.

A rule marked `not yet` is shown as an **open gap**, and what is under `## Planned` as future work.
The recipe is thin; a script does the work. typst is added to `scripts/setup.sh`. All of it is in
English.

## Example

The developer of a club's variant keeps a tile with a list of referees. Its `README.md` says under
`## Data` that names and telephone numbers are stored, why, and that a number goes when the referee
is removed. The variant's `docs/rules/data.md` has:

```markdown
## Rules

V-DATA-1: A referee's telephone number is deleted when the referee is removed from the list.
Enforced by: test v_data_1_remove_deletes_the_number. (ADR 0016)
```

Someone renames the test, and `just lint` refuses the rule until the line names a test that is
there. Before the yearly meeting the developer runs `/skali:rules-review`, which leaves its report
in `.skali/rules-reviews/`, and then `just rules-pack club` in the same checkout. The board gets
one PDF with the rules, the tiles, what each stores and what is not yet in place.

## Consequences

- Positive: an agent reads a short list of rules for the area it works in.
- Positive: lint shows a broken link between a rule and its test.
- Positive: a customer gets one dated document that shows gaps and plans as such.
- Negative: one more thing to keep in step when a decision record changes. Lint does not see that a
  rule's text is out of date.
- Negative: the pack is only as true as the documents, the Data sections and the last report.
- Negative: the first rules-review run will report many gaps.
- Negative: a test's name carries the id, so a rule that is moved or split means renaming tests.
- Negative: the search of text can be met by a function that is not a test. Review has to see that.
- Negative: the tiles' Data sections and the template of `just new-tile` must be rewritten to the
  four lines before lint can ask for them.
- Negative: the report is in one checkout only. The pack has to be made where the review was run,
  and an older report is gone after the next run.

## Decided by the developer

- The Data section has the four lines Stored, Personal data, Why and Deleted, as in §5.
- A variant's rule ids have the `V-` prefix, as in §6.
- Lint finds a test by the rule id in its name, and a writer of a rule document may rename an
  existing test so that it carries the id, as in §3.
- The rules-review report is not committed, because it lists broken security rules with file and
  line and skali's `main` goes to GitHub. It goes to `.skali/rules-reviews/`, which git already
  ignores and `just clean` keeps, as in §8.
