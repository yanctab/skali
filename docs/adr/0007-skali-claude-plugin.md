# ADR 0007: A skali plugin for coding agents

- Status: Accepted
- Revised: 2026-12-20 (the plugin is its own repo, `skali-claude-plugin`, made outside the
  skali project; section 1)
- Date: 2026-12-19

## Context

- skali is meant to be a base that coding agents build customer projects on (`docs/vision.md`).
  Agents must follow skali's rules: the module contract (ADR 0005), the boundary rules and just
  recipes (ADR 0003), TDD, branches and commit format.
- The ywflow plugin (`ywflow-claude-plugin` v2.0.4) has a good workflow:
  `/planning-session`, `/new-prd` → `/prd-to-issues` → `/execute` (TDD, one PR per issue),
  helper agents (test-runner, lint-checker, issue-runner, pr-creator) and a post-edit lint hook.
- In practice its rules are not always followed. Looking at the plugin:
  1. **Almost every rule is prose** (in `CLAUDE.md`, skills and agents): "never call cargo
     directly", "never commit to main", "Conventional Commits, no exceptions", "test must fail
     first". Prose is advice to the model; it drifts in long sessions and after context
     compaction.
  2. **The only hook does not work.** `post-edit-lint.sh` runs with `set -e`; when `make lint`
     fails, the script exits at the assignment with make's code (2) and prints nothing. Claude
     is told the hook failed but never sees the lint errors. (Checked by running it against a
     failing lint target. Fixed in the ywflow repo on 2026-12-20, branch
     `fix/post-edit-lint-reporting`.) It also runs the whole lint after every edit, which is slow for Rust.
  3. **Unused hook types** that can enforce rules: `PreToolUse` (stop a command or edit before it
     runs, with a reason), `Stop`/`SubagentStop` (do not let the agent finish while tests or lint
     fail), `SessionStart` (re-inject key rules and status, also after compaction).
  4. Agents do not set their `model`; `ywflow.yaml` names old models.
  5. Tests check the text of skill files (line numbers, greps), not behaviour.
  6. `commands/` only wraps `skills/` (two copies of every entry point).
- skali uses just, not make (ADR 0003). Agents other than Claude Code (Codex, Cursor, ...) may
  also be used, through `AGENTS.md`.

## Decision

### 1. A skali plugin in its own repo, made outside the skali project

*Revised 2026-12-20.* The first version of this section put the plugin inside the skali repo
(`claude-plugin/`). It is now a separate project:

- **Code:** the plugin lives in its own repo, `skali-claude-plugin`. It starts as a clone of
  `ywflow-claude-plugin` (with the lint hook fix) and is changed to use just instead of make.
- **Who does it:** the plugin is made and maintained outside the skali project. How it is
  distributed (marketplace entry, stable and dev versions) and how it relates to ywflow is
  decided there, not in skali's ADRs. Nothing in the skali repo contains plugin code.
- **What skali provides for it:** the fixed just recipe names (ADR 0003), `skali describe --json`
  and `just --dump --dump-format json` (§4), the git hooks installed by `just setup` and the CI
  checks (§2), and `CLAUDE.md`/`AGENTS.md` with the rules.
- **What skali expects from it:** sections 2 to 5 below. They are the requirements the plugin
  is built to, not work done in the skali repo.
- **Projects** enable the plugin in their committed `.claude/settings.json`, so anyone (or any
  agent session) opening the project is offered it.
- **Version match:** one plugin version serves projects pinned to different skali tags. The
  `SessionStart` hook compares the plugin's supported skali range with the project's pinned tag
  and warns on a mismatch. Most version-specific facts come from `skali describe --json` anyway
  (§4), not from the plugin text.

### 2. Rules are enforced, not only written

Each rule is checked at the earliest layer that can check it mechanically. Prose in `CLAUDE.md`
explains the why; the checks make it non-optional.

| Layer | Who it covers | Checks |
|---|---|---|
| CI (final say) | everyone | lint, tests, contract tests, boundary check, stale OpenAPI, commit format |
| git hooks (installed by `just setup`) | humans and every agent | commit message format, no commits on `main`, formatting of staged files |
| plugin hooks (earliest feedback) | Claude Code | see below |

Plugin hooks:

- **Before a shell command** (`PreToolUse` on Bash): deny direct `cargo`, `npm`, `npx`, `sqlx`,
  `docker compose` calls with the matching just recipe in the reason ("use `just test`"); deny
  `git commit`/`git push` on `main` and `--no-verify`.
- **Before an edit** (`PreToolUse` on Edit/Write): deny edits inside `skali/` from a project repo
  (boundary rule; say where the extension point belongs instead), edits to generated files
  (OpenAPI types), plain-text secrets, and edits to migrations that are already applied.
- **After an edit** (`PostToolUse`): a fast check of only the changed file
  (`just lint-file <path>`), errors written to stderr with exit code 2 so Claude sees them.
- **Before finishing** (`Stop`, `SubagentStop`): run `just lint` and `just test` when code
  changed; if they fail, Claude is not allowed to stop and gets the short failure list (with a
  guard so it cannot loop forever).
- **At session start and after compaction** (`SessionStart`): a short status: skali version,
  branch, active issue, recipe names, and the five rules that matter most.

### 3. Skills and agents

- Skills only (no `commands/` copies):
  - `/init-variant`: run inside a customer's variant repo; adds skali as a submodule pinned to
    a version, checks the hook-up points (`skali/skali.just`, `skali/tiles/`), writes the variant
    file (ADR 0010 §4), justfile, CI, deploy config and `CLAUDE.md`/`AGENTS.md`, and verifies
    with `just --list`.
  - `/new-tile`: a module from the contract (ADR 0005 §13), with its tile PRD.
  - `/planning-session`, `/new-prd` (with the tile PRD template), `/prd-to-issues`, `/execute`.
  - `/upgrade-skali`: move the submodule to a new tag, read the changelog, apply migrations of the
    contract, run checks.
- Agents declare `model` and only the tools they need; model names are set in one place.
  test-runner, lint-checker, issue-runner and pr-creator come from ywflow (on just), plus a
  `contract-reviewer` that checks a change against the module contract (permission on every
  route/job/tool, no project names in skali, settings schema, translations).

### 4. Facts come from the code, not from prose

Skills and agents read `skali describe --json` (modules, tiles, permissions, jobs, MCP items) and
`just --dump --dump-format json` (recipes) instead of describing them in text, so they cannot go
stale.

### 5. The plugin is tested

- Every hook script has tests: feed it the JSON Claude Code sends, check exit code and message.
  This would have caught the silent lint hook.
- Behaviour tests (evals, e.g. with `claude plugin eval`) for the main flows: "`/new-tile` gives a
  module that passes the contract tests", "a direct `cargo test` is denied with the right
  recipe", "the agent cannot finish with a failing test".
- These run in the plugin repo's CI.

### 6. Other agents

`AGENTS.md` carries the same rules for agents other than Claude Code. They get the git hooks and
CI, not the plugin hooks.

## Consequences

- Positive: rules hold in long sessions and after compaction, because hooks do not depend on the
  model remembering them.
- Positive: the skali repo stays free of plugin code, and the plugin can be released on its own.
- Negative: plugin and platform can drift apart; the version check at session start and the
  facts read from `skali describe --json` limit this.
- Positive: humans and other agents are held to the same rules through git hooks and CI.
- Negative: hooks add a little time to each command/edit and at the end of a task; they must stay
  fast (file-level checks after edits, full checks only at the end).
- Negative: two plugins exist (ywflow and skali) with a shared origin; fixes may have to be made
  in both.

## Open questions

- None. The ywflow lint hook was fixed in the ywflow repo on 2026-12-20 (errors now go to stderr
  with exit code 2); the skali plugin starts from the fixed version.
