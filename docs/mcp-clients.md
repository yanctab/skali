# MCP clients: checklist and quirks

skali has no code for any one client (ADR 0006 §2). Instead the endpoint is checked by hand with
real clients, and what differs between them is written down here.

## State

| Client | Checked | Against | Result |
|---|---|---|---|
| MCP Inspector 2.20.0 (`--cli`) | 2026-12-25 | local `skali serve` | lists and calls all three tools |
| Claude Code 2.1.358 | 2026-12-25 | local `skali serve` | lists and calls all three tools; answers the question below correctly, with the source URL |
| Claude.ai, custom connector | not yet | needs a deployed instance | |
| ChatGPT, custom connector | not yet | needs a deployed instance, and a plan that allows custom connectors | |

## Before a check

1. Crawl a site that has a page with fees into the library, as an admin:
   `just run <variant> context crawl --as <email>`.
2. Turn on MCP and anonymous access on the MCP page of the admin interface.
3. Grant the `context` tile to the public in the panel's edit view.
4. `just run <variant> mcp list` shows `search_context`, `list_documents` and `get_document`.

## The checks

In each client: the three tools are listed, each can be called, and the question "What does
training cost for under-12s?" gets the amount on the fees page, with that page's URL.

**MCP Inspector**

```
npx @modelcontextprotocol/inspector --cli http://localhost:<port>/mcp --transport http --method tools/list
npx @modelcontextprotocol/inspector --cli http://localhost:<port>/mcp --transport http \
  --method tools/call --tool-name search_context --tool-arg query=avgifter
```

**Claude Code**

```
claude mcp add --transport http club http://localhost:<port>/mcp
```

Then ask the question in a new session.

**Claude.ai and ChatGPT** connect from the provider's servers, so they need an instance that the
internet reaches over https; `localhost` does not work. Add a custom connector with the address
`https://<host>/mcp` and no login, then ask the question in a new chat.

## Quirks

**All clients**

- `SKALI_PUBLIC_URL` must be the address the client uses. A request with another `Host` is refused
  with 403 "Host header is not allowed", for instance through a tunnel or proxy that the setting does
  not know.
- A request with the `Origin` of another site is refused with 403 `cross_site`, so a client that
  runs in a web page of its own cannot connect.
- A request with an `Authorization` header is refused with 401 until login over MCP exists. Leave
  tokens and login out of the client's settings.

**MCP Inspector**

- Its calls are logged with the client name `node`, not "inspector".

**Claude Code**

- It loads the tools only when it needs them, through a tool search of its own. A session's first
  call is therefore `ToolSearch`, not one of skali's tools.
- It translates an English question to Swedish search words by itself, and usually reads the whole
  page with `get_document` before it answers.
