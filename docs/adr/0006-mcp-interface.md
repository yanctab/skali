# ADR 0006: MCP interface

- Status: Accepted
- Revised by: ADR 0010. Where this ADR says "admin UI" for context upload, review, prompts and
  MCP settings, read "the `context` or `mcp` tile's page"; who may use those pages is whoever
  the admin gave the tile to. Crawlers are a second source for the context library (§4).
- Revised by: ADR 0020 (modules declare MCP tools only, for now; there is no `mcp` tile, and the
  settings are in the admin interface; MCP calls go to the logs, not to the audit log)
- Revised by: ADR 0023 (§4 and §5, for this version: an upload keeps the Markdown and the file's
  name only; no visibility or "allowed for LLM" per document; a section instead of a kind;
  conversion in the request; `context.configure`)
- Revised by: ADR 0032 (§4: the search follows the library's own language, not the interface's)
- Date: 2026-12-19

## Context

- skali should help small organizations (clubs, boards, small companies) use LLMs (`docs/vision.md`).
  The main idea: the organization uploads its context once (documents, logos, brand rules,
  templates) and connects whatever LLM it uses to it. Switching LLM vendors then costs nothing,
  and every LLM writes in the same style and with the same facts.
- The MCP interface is part of skali (ADR 0005 §11). Modules can add **resources** (read data and
  documents), **tools** (actions) and **prompts** (templates) through `.mcp(...)` on the
  descriptor. Each one is tied to a declared permission and runs with the same `Ctx`, `actor()`
  and `authorize()` as HTTP, CLI and jobs.
- The built-in `context` module is the first MCP provider: a library of the organization's own
  documents, set up by trusted admins, converted to Markdown and searchable (§4).
- Users connect their own Claude or ChatGPT account (or Claude Code, or any MCP client). The LLM
  runs at the provider, on the user's account and cost. skali never calls an LLM itself in this
  ADR.
- Users are not technical (ADR 0002). Connecting must be "paste a URL, log in, allow".
- Spec: the MCP revision current at the time of writing is **2026-07-28**. It has a stateless core
  (each request carries protocol version and capabilities) and authorization based on OAuth 2.1
  with Protected Resource Metadata. Check the then-current revision when building.
- Rust SDK: the official `rmcp` crate has a streamable HTTP server transport that can be mounted in
  Axum. The OAuth layer has to be wired by us.

## Decision

### 1. Endpoint

- One remote MCP endpoint per deployment: `https://<host>/mcp`, streamable HTTP, served by the
  `api` service (same binary, `serve` mode). No extra container.
- Stateless: no session state on the server between requests, so the api can restart or scale
  without breaking connections.
- Built on `rmcp`. skali wraps it: it collects the MCP items from all registered modules, checks
  every call against the token and permissions, and writes an audit entry.
  (Revised by ADR 0020: the items are tools only for now, and a call is written to the logs, not to
  the audit log.)
- The server name, title and its instructions text (what this server is for, how to use it) are
  settings in the admin UI, so a club and a company describe themselves differently.
- MCP can be switched off per deployment (`mcp.enabled`).

### 2. Client-neutral

- skali follows the MCP spec and has no code specific to Claude, ChatGPT or any other client.
- Clients differ in which features they use (all call tools; resources and prompts vary), how they
  register and which plans allow custom connections. This is handled by testing, not by design:
  each phase is tested against Claude, ChatGPT and Claude Code, and quirks are written down in the
  docs.
- The allowed redirect hosts (§3) are a setting, with these three clients as defaults.

### 2b. Two kinds of access

| Access | Who | Sees | Can do |
|---|---|---|---|
| Anonymous | anyone with the URL | public documents, public prompts | read only |
| Connected | a skali user who logged in through OAuth | what their roles allow, limited by the token's scopes | read; write tools later (§6) |

- Anonymous access is a setting (`mcp.anonymous`), off by default. When on, it is the same data
  the public website already shows.
- There is no separate MCP user database: a connection always belongs to an existing skali user,
  created by an admin as in ADR 0002.

(Revised by ADR 0023: a document has no visibility of its own. Who may read the library, all of
it, is decided by the grant of the `context` tile.)

### 3. OAuth: skali is the authorization server

- skali already has users, passwords, sessions and roles, so it issues the MCP tokens itself.
  An external identity provider (ADR 0002 later options) can take this role later without
  changing modules.
- Flow, as the MCP spec describes:
  1. The client calls `/mcp`, gets `401` with a pointer to
     `/.well-known/oauth-protected-resource`, which names skali as the authorization server
     (`/.well-known/oauth-authorization-server`).
  2. The client registers (the registration methods the spec lists: client ID metadata document
     or dynamic client registration).
  3. The user's browser opens skali's normal login page, then a **consent page**: "Claude wants
     to read documents in Example Club as Anna Svensson. Allow / Deny", with the scopes in plain words.
  4. Authorization code + PKCE (S256), `iss` in the response, tokens bound to the `/mcp`
     resource.
- Tokens: opaque random strings, stored hashed in Postgres (not JWTs), so revoking is a row
  update. Access token 1 hour, refresh token 30 days, rotated on use.
- Scopes: `mcp:read` now, `mcp:write` later. What a call may do is **both** allowed by the
  scope **and** by the user's roles. A token never gives more than the user has.
- **Connections page:** each user sees their connected apps (client name, scopes, last used) on
  the account page and can disconnect. Admins see all connections in the admin UI and can revoke
  any of them. Deactivating a user revokes all their tokens.
- **Allowed clients: a short list by default** (decided 2026-12-20). Only clients whose redirect
  host is on the list may register: Claude (claude.ai), ChatGPT (chatgpt.com) and Claude Code
  (localhost). The list is a setting on the `mcp` tile's page; whoever has that tile adds or
  removes hosts. A client that is not on the list is refused before the user sees a consent page.
- Personal access tokens (create a token in the account page, paste it into a client) are **not**
  offered at first. Add them only if a client we need cannot do OAuth.

### 4. The context library: upload, convert, index

`context` is a small indexer for one organization's own material, behind an admin interface that a
non-technical person can use.

**Who sets it up:** uploading and editing context needs the permission `context.manage`, which
only the `admin` role has by default (an admin can give it to another role later, for example
`board`). Everyone who adds context is a trusted person. Setting up the context is part of
getting a new organization started: the admin UI shows it as a first-run step next to branding
and users ("Upload your logo, brand guide and key documents").

(Revised by ADR 0023: the permission is the existing `context.configure`.)

**Pipeline** (runs as a job in the `worker`, never in an API request):

(Revised by ADR 0023, for this version: conversion runs in the request, with limits; only the
Markdown and the file's name are kept, not the original file, and only the current text, not old
versions; a document has a section that the admin types, not a kind, a visibility or an "allowed
for LLM" flag; spreadsheets, PowerPoint, HTML, images and OCR are not there yet.)

1. **Upload** in the admin UI: drag and drop, choose kind (configurable list, for example
   `brand`, `template`, `policy`, `minutes`), visibility and "allowed for LLM" (§5). The original
   file is stored unchanged.
2. **Convert** to the format LLMs read best:
   - text documents (PDF, Word, ODT, PowerPoint, HTML, plain text) → **Markdown**, keeping
     headings, lists and tables;
   - spreadsheets → Markdown tables per sheet (CSV kept alongside for large sheets);
   - images (logos, photos) → kept as images, with a short text description the admin can edit;
   - scanned PDFs → OCR, marked "check the text".
   Conversion is behind one converter interface, so tools can be swapped. First choice:
   **pandoc** for Word/ODT/HTML/PowerPoint and **poppler** (`pdftotext`) for PDF, installed in the
   worker image; a stronger PDF/OCR tool (for example docling) later if needed.
3. **Review:** the admin sees the converted Markdown next to the original and can fix it. The
   edited Markdown is what the LLM gets. A new upload of the same document makes a new version;
   old versions are kept.
4. **Index:** the Markdown is split into sections by heading and indexed with Postgres full-text
   search (dictionary from the deployment's language). Semantic search (pgvector, needs an
   embedding model) can be added later without changing the MCP tools.
   (Revised by ADR 0032: the dictionary follows the library's own language, which is separate from
   the interface's. It stays Swedish for now.)

**Second source: crawlers (ADR 0010 §5).** A crawler tile (first: `svenskalag`) fetches public
web pages on a schedule, converts them to Markdown and stores them in the same library, each
marked with its source URL and fetch time. Crawled pages are allowed for LLM by default and
skip the review step; they are indexed and exposed over MCP like uploaded documents, always
with their source URL.

**What MCP exposes from it:**

(Revised by ADR 0023: everything in the library, to all who may read it; `section` filters, not
`kind`; there is no original file to give. Resources and prompts wait, ADR 0020.)

- **Resources:** each document the caller may see and that is allowed for LLM use, as
  `skali://context/<id>` (the Markdown); images as image resources; the original file on request.
- **Tools (read only):** `search_context(query, kind?)` returning matching sections with links to
  their documents, `list_documents(kind?)`, `get_document(id)`.
- **Prompts:** templates the admin writes in the admin UI, for example "Write in our style"
  (tone of voice, writing rules, facts about the organization), "Board meeting minutes",
  "Newsletter". A prompt can pull in documents (brand guide, logo) as embedded resources.
- **Brand kit:** not a separate module; it is documents of kind `brand` plus prompts using them.
- **Everything is reachable through tools.** Not every client shows resources or prompts, so the
  same content is also offered as tools (`get_document`, `get_prompt(name)`, `list_prompts`).
  Resources and prompts are an extra for clients that support them.

### 5. What may reach an LLM

Sending data to Claude or ChatGPT means it leaves skali and is processed by that provider.

(Revised by ADR 0023, for this version: a document has no visibility and no "allowed for LLM"
flag, so the first two points below do not hold. Everything in the library is for all who may read
it, and a document that is not meant for all of them is not uploaded.)

So, in addition to the document's visibility (public, logged in, role):

- Each document has an **"allowed for LLM"** flag. Default: on for public documents, off for
  everything else. The admin turns it on per document (or per kind).
- MCP only ever returns documents with the flag on, even to an admin.
- Module data (for example Match calendar matches) follows the same idea: a module states per MCP
  item that it exposes data, and it is reviewed like any permission.
- Sensitive personal data (members' contact details, children, finances) is never
  exposed over MCP.
- The privacy notice of a deployment says that users can connect LLM providers and what that
  means.

### 6. Write tools, later

- Not in the first versions. When added (for example "suggest a reschedule", "create a draft
  news item", "log 2 hours on customer X"):
  - they need the `mcp:write` scope **and** the same permission as in the UI;
  - they are marked with the MCP tool annotations (read-only, destructive, idempotent) so clients
    ask the user before running them;
  - they create proposals or drafts where possible, rather than final changes;
  - every call is in the audit log with the client name.

### 7. Security: what actually matters

Since only trusted admins add context, the uploaded material itself is not the risk. What needs
care is who can **read** it and where it **goes**:

- **Reading:** restricted documents (board, members) must only reach users with that role, over
  MCP exactly as on the website. Same `authorize()` check, tested per role.
- **Tokens:** a connected app acts as the user. A leaked token gives the same access as that user
  until it expires or is revoked, hence short-lived tokens, the connections page and revoke.
- **Data leaving skali:** anything the LLM reads is sent to that LLM provider. This is handled by
  the "allowed for LLM" flag (§5), not by technical security.
- **Abuse of the public endpoint:** rate limits per token and IP, response size limits (long
  documents are paged), `Origin` header check.
- **Audit:** every MCP call is logged (user, client, item, short arguments, result size).
  (Revised by ADR 0020: MCP calls go to the logs, ADR 0009, not to the audit log.)

(Revised by ADR 0023: there are no restricted documents yet and no "allowed for LLM" flag. What
limits what leaves skali is what is uploaded and who is granted the `context` tile.)

Prompt injection (text in a document that tries to steer the LLM) only becomes relevant when
content comes from outside the trusted circle, such as crawled web pages or text submitted by
members, and when write tools exist. Until then it is noted, not designed for; §6 keeps write
tools narrow and confirmed by the user for that reason.

### 8. Testing and development

*Revised by ADR 0020: a call made while testing, like any MCP call, goes to the logs (ADR 0009),
not to the audit log.*

- CLI, without a client or network, like other modules (ADR 0005 §9):
  - `skali mcp list --as <email>`: what that user would see;
  - `skali mcp call search_context '{"query":"logga"}' --as <email>`;
  - `skali mcp stdio --as <email>`: local stdio server for Claude Code during development
    (only where the CLI already has database access).
- MCP Inspector against a local `serve` for the real HTTP and OAuth flow.
- Automated: tests that every MCP item has a declared permission; permission tests per role and
  scope (same table as for HTTP); Hurl tests for the OAuth endpoints; a test that documents with
  the LLM flag off never appear.

### 9. Order

1. **Public read-only:** `/mcp` with anonymous access to public documents and prompts. Proves
   the endpoint with Claude and ChatGPT.
2. **OAuth:** consent page, tokens, connections page, per-user read of restricted documents.
3. **Project modules:** `.mcp(...)` in project modules (for example Match calendar's public
   matches, the user's time entries).
4. **Write tools,** one at a time, each with its own short review.

## Consequences

- Positive: one place for an organization's context, usable from any LLM; switching vendor is a
  new connection, not a migration.
- Positive: no new login system and no new permission model; MCP is one more entry point to the
  same rules.
- Positive: skali pays no LLM costs and holds no LLM API keys.
- Positive: documents are converted once to reviewed Markdown, so every LLM gets the same clean
  text instead of parsing PDFs on its own.
  (Revised by ADR 0023: the admin's preview is the review, and the text of a PDF is plain.)
- Negative: conversion needs external tools (pandoc, poppler) in the worker image, and complex
  PDFs may need manual fixes in the review step.
  (Revised by ADR 0023: they are needed by the program itself, there is no worker.)
- Negative: skali becomes an OAuth authorization server, which is security-critical code. It must
  follow the spec closely and be tested well.
- Negative: data leaves skali once a user connects an LLM. The "allowed for LLM" flag and the
  privacy notice limit this, but cannot undo it.
  (Revised by ADR 0023: there is no such flag; see §5.)
- Negative: MCP and client support move fast (new spec revisions twice a year). The `rmcp` version
  and spec revision must be kept current.

## Open questions

- Search starts with Postgres full-text (§4). Whether semantic search (pgvector) is needed early
  is judged when the first users have tried it.
