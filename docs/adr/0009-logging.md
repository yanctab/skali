# ADR 0009: Logging

- Status: Accepted
- Date: 2026-12-19

## Context

- Every part of skali should log the same way: HTTP handlers, jobs, CLI commands, MCP calls,
  modules written by projects or coding agents, and (for errors) the frontend.
- Logging a line must be one line of code, with no setup in the module.
- It must be easy to manage **without** Grafana: the first deployments run on a local cluster
  (ADR 0008) and nobody should need a log system to find out what went wrong. Sending logs to
  Grafana later must not require changes in the code.
- skali already has two records that are **not** logs and must not be mixed up with them:
  - the **audit log** (ADR 0002/0005): who did what, stored in the database, kept long, shown in
    the admin UI;
  - **job run history** (ADR 0005 §9): each run with status and summary, in the admin UI.
  Logs are for whoever runs and develops the system: what happened inside, and why something
  failed. They are short-lived.

## Decision

### 1. One library: `tracing`

- The backend uses the Rust `tracing` crate, which Axum, tower-http and sqlx already use, so
  their logs come out the same way as ours.
- skali sets it up once in `skali::run`; modules never configure logging. A module just writes:

  ```rust
  tracing::info!(match_id = %m.id, new_date = %date, "reschedule suggested");
  tracing::warn!(url = %url, status = resp.status().as_u16(), "team page fetch failed, will retry");
  ```

- Fields are named values (`match_id = ...`), not text glued into the message, so they can be
  searched and filtered later.

### 2. Context is added automatically

skali opens a span for every request, job run, CLI command and MCP call. Every line logged inside
it carries, without the module doing anything:

| Field | Example |
|---|---|
| `entry` | `http`, `job`, `cli`, `mcp` |
| `module` | `matchcalendar` |
| `request_id` / `job_run_id` | links lines that belong together; the request id is also returned in an HTTP header and shown on error pages, so a user can quote it |
| `actor` | user id or `system` (never the email address) |
| `route` / `job` / `command` / `tool` | `POST /api/svc/matchcalendar/suggestions`, `calendar.sync` |

Plus one summary line per HTTP request (method, route, status, duration) and per job run.

### 3. Output: always to the process's output, two formats

- Logs go to **stderr** in every mode. (In the CLI, stdout is reserved for JSON results, so logs
  never break `skali matchcalendar fetch > out.json`.)
- `SKALI_LOG_FORMAT=pretty`: colourful and readable, the default for `cargo run`, the CLI and
  tests.
- `SKALI_LOG_FORMAT=json`: one JSON object per line, the default in the cluster (set by the Helm
  chart).
- Level with `SKALI_LOG`, using the usual filter syntax: `info` by default,
  `SKALI_LOG=info,matchcalendar=debug` to see more from one module. Changeable per deployment in
  the values file, without a new image.

### 4. Levels, with one rule each

| Level | Use for | Example |
|---|---|---|
| `error` | something failed and a person should look | ingest failed, mail could not be sent |
| `warn` | something odd that the system handled | a fetch failed and will be retried |
| `info` | normal events worth seeing in production | request summary, job finished, user invited |
| `debug` | details for finding a bug | parsed 42 matches from page X |
| `trace` | very detailed, local only | full parsed structures |

### 5. What is never logged

- Passwords, session cookies, tokens, invitation and reset links, API keys, secrets from
  settings: these use a `Secret` type that prints as `[redacted]`, so they cannot be logged by
  accident.
- Email addresses and names: log the user id instead.
- Content of context documents, uploaded files and mail bodies.
- A test greps the logs of the whole test suite for known test secrets and fails if one appears.

### 6. Managing logs without Grafana (the starting point)

- **`just logs`** is the one way to read logs:
  `just logs club-prod [--part api|worker|site|db] [--since 1h] [--level warn] [--follow]`.
  It reads the container logs from the cluster and shows the JSON lines in the pretty format.
  `just logs club-prod --request <id>` shows everything for one request.
- Kubernetes keeps recent container logs and rotates them by size; that is the retention at
  first (days, not months). Enough to debug, not an archive.
- **Recent problems in the admin UI:** skali also stores `warn` and `error` events (message,
  fields, request id, time) in a small database table, kept for 30 days and rate limited. The
  admin UI shows them as "Recent problems" with a filter per module. A non-technical admin can
  see that something is wrong and pass on the request id, without a terminal.
- Optional mail to the admins when a new kind of error appears (at most one mail per error kind
  per hour). Off by default; a setting in the admin UI.

### 7. Other sources

- **Frontend:** unhandled browser errors are sent to `POST /api/client-errors` (rate limited, no
  personal data) and logged by the backend with `entry = frontend`, so they show up in
  `just logs` and "Recent problems".
- **Third-party containers** (Postgres, Traefik, Argo CD): their own output, read with the same
  `just logs`.
- **Scripts** behind just recipes: plain text to stderr; they are developer tools.

### 8. Later: Grafana

- Adding Loki and a log collector to the cluster (ADR 0008 §6) picks up the JSON lines from the
  container output as they are. No code or format changes.
- Traces (timings across request, database and outgoing HTTP) can be added later by exporting the
  same `tracing` spans with OpenTelemetry. Also no change in modules.

## Consequences

- Positive: one line to log, the same in every entry point; the context (who, which request,
  which module) is always there.
- Positive: works on day one with only `just logs` and the admin UI; Grafana is an add-on.
- Positive: secrets and personal data are kept out by types and a test, not by discipline alone.
- Negative: container logs are lost after rotation until Loki is added; accepted for the first
  deployments.
- Negative: the "Recent problems" table is one more thing to keep small (retention, rate limit).
