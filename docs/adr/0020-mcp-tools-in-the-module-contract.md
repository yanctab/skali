# ADR 0020: MCP tools in the module contract

- Status: Accepted
- Date: 2026-12-23
- Changes: ADR 0006 (§1, §7 and §8: where MCP items come from, what this first version serves,
  where the settings are, and where calls are recorded), ADR 0010 (§5: no `mcp` tile, the
  crawler's schedule and what it keeps), ADR 0012 (§2: what the contract holds), ADR 0005 (§10 and
  §11: MCP on the descriptor, `mcp` is not a built-in tile). See "Edits made in other documents"
  at the end.

## Context

- ADR 0006 serves the organization's context to any LLM at `/mcp`, with resources, tools and
  prompts that modules add to their descriptor. None of it is built, and the contract of ADR 0012
  says nothing about MCP.
- The first thing to serve is a library of the club's public web pages, in the `context` module.
  Tools are enough for that, and every MCP client calls tools (ADR 0006 §2).
- Other modules, such as `games`, will want to offer their data later, without a change to the
  endpoint.
- ADR 0010 §5 puts the endpoint and its settings in a tile of its own, `mcp`. The settings are
  about skali itself, which is what the admin interface is for (ADR 0010 §6).
- Login over MCP (ADR 0006 §3) is a large piece of work of its own. A public library is useful
  without it.

## Decision

### 1. A module declares MCP tools

- A module may declare **MCP tools** on its descriptor. A tool has:
  - a **name** and a **description**, which the LLM reads;
  - an **input schema**, as JSON Schema;
  - a **permission**;
  - a **handler**, which gets the same `Ctx` as a route's handler;
  - the MCP **read-only annotation**.
- **Each tool names one of the module's own permissions**, as a route and a command do (ADR 0018).
  A build with a tool without a declared permission does not start.
- **A tool's name is 1 to 64 characters of letters, digits, `_` and `-`**
  (`^[A-Za-z0-9_-]{1,64}$`), which every MCP client accepts. A build with another name does not
  start, with a message naming the module and the tool.
- **Tool names are shared by every tile in a build** over MCP. Two tools with the same name in one
  build, from any tiles, also a variant's own, stop the program from starting, with a message
  naming both modules.
- skali checks a call the same way as a request to a route: the tile the action belongs to has to
  be turned on and granted to the caller, and the action's own rule has to hold (ADR 0011,
  ADR 0012 §5).
- **Only tools.** MCP resources and prompts are added to the contract by the PRDs that need them.

### 2. The MCP service is part of skali

- The service lives in `backend/crates/server`, not in a tile. There is one endpoint per
  deployment, `/mcp` (ADR 0006 §1).
- It collects the tools of every module in the build and answers **`initialize`**,
  **`tools/list`** and **`tools/call`**.
- It **lists to a caller only the tools that caller may call**, and checks again on each call.
- A module adds a tool without any change to the service.
- **`describe` lists the tools** of a build, as it lists routes and commands.

### 3. Callers are anonymous until OAuth

- Until login over MCP exists (ADR 0006 §3), every caller is **anonymous**.
- An anonymous call passes when MCP is on, anonymous access is on, and the tool's tile is granted
  to the public.
- **A request with an `Authorization` header is refused.** skali cannot check it, and answering as
  anonymous would look like a login that worked.
- The protections of ADR 0006 §7 hold. With no token, the rate limit is per IP address.

### 4. The settings are the platform's

- The MCP settings are **stored by the platform** and edited in the admin interface, not on a tile
  page: MCP on or off, anonymous access on or off, the server name, the server instructions and
  the rate limit: the requests one address may make a minute, 60 by default, from 10 to 600.
  Both switches are **off** by default. When MCP is off, `/mcp` answers 404.
- A change of the settings is written to the audit log, as `mcp.settings.updated`. `mcp` is
  therefore a name that no module may have (ADR 0018 §1).

### 5. Long results come in parts

- **The service** returns a result above its size limit in parts, with a marker for the next part.
  A tool returns its whole result and does nothing for this.

### 6. Calls are logged, not audited

- Every MCP call is written to the **logs** (ADR 0009): the tool, short arguments, the result size,
  the client name the client sends, the caller and the address.
- It is **not** written to the audit log. The audit log is who did what to skali and its data; a
  call here only reads, anyone may make it, and an LLM makes many of them.

## Example

A club grants the `context` tile to the public and turns on MCP with anonymous access. A member
adds `https://skali.club.example/mcp` to an LLM client and asks what training costs. The client
gets `search_context` in `tools/list`, calls it and answers with the page's address. The office
then takes the public grant away. The next `tools/list` is empty, and a call to `search_context`
is refused. The `games` module can declare a `list_games` tool later, with one of its own
permissions, and the same endpoint serves it.

## Consequences

- Positive: a module's data reaches any LLM by declaring a tool, with the same permission check as
  routes and commands.
- Positive: what an anonymous caller can reach is visible in the grants, like everything else.
- Positive: no tile has to be in a build for the endpoint and its settings to exist.
- Negative: until OAuth, only what is granted to the public can be used over MCP, and turning on
  anonymous access is the only way to connect.
- Negative: there are no resources or prompts yet; the server instructions are the only guidance
  skali gives an LLM beyond the tool descriptions.
- Negative: who called what is in the logs only, which are short-lived (ADR 0009 §6).
- Negative: MCP settings and the endpoint make the platform larger, also in a build where no module
  has a tool.

## Edits made in other documents (2026-12-23)

- ADR 0006: header line; §1, §7 and §8 marked "revised by ADR 0020": MCP calls go to the logs, not
  to the audit log, and §1 has tools only for now. So §9 step 1 has no prompts yet. Where the ADR
  says MCP settings are on the `mcp` tile's page, read the admin interface. §6 on write tools is
  not changed.
- ADR 0010: header line and a note in its list of edits; §5 marked "revised by ADR 0020". There is **no `mcp` tile folder**: the
  `mcp` in the examples of §3 and §4 is only an example of a name. The "Connect your LLM" entry
  becomes part of the panel shell in its own PRD, and a user's connections come with OAuth. The
  crawler **gets a schedule now**, the module's tick (ADR 0018), as well as Crawl now. "It never
  stores player names and collects no contact details" becomes **"it leaves out the pages that list
  people (by the default excludes) and drops contact links; public page text is stored as
  published"**.
- ADR 0012: header line.
- ADR 0005: header line.
