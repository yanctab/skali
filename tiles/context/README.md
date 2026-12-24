# Module: context

A library of the organization's own pages in Markdown, filled by a crawler of its Svenskalag
website and read by an LLM over MCP (ADR 0006, 0010, 0020).

So far the module has its three tiles, the settings of the Svenskalag source and a command that
crawls the site into the library. Showing the pages, search and the MCP tools are not built yet,
and nothing crawls on a schedule.

## Tiles

| Id | Title | Icon | Page | Who gets it by default |
|---|---|---|---|---|
| `context-admin` | Context settings | `library` | `/context/admin` | admins only; hidden |
| `context-search` | Context search | `search` | `/context/search` (a placeholder until the search is built) | admins only, until an admin grants it |
| `context` | Context library | `book-open` | none: access only | admins only, until an admin grants it; it may be granted to the public |

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `context.configure` | set up the source and crawl | logged in | `context-admin` |
| `context.search` | search the library in the panel | logged in | `context-search` |
| `context.read` | read the library over MCP | public | `context` |

Granting one of the tiles gives nothing of the others.

The `context` tile has no page, so members never see it on the panel. An admin grants it in the
panel's edit view, the only place the panel draws it.

## The Svenskalag source

One source per deployment, set up on the Svenskalag tab of `context-admin`.

| Setting | JSON | Default |
|---|---|---|
| Start address | `start_url` | none |
| Other addresses of the same site | `other_urls` | none |
| Sections: name, description, URL patterns, interval `1d`, `7d`, `30d` or `once` | `sections` | see below |
| Exclude patterns | `excludes` | see below |
| Pause between requests, in milliseconds | `pause_ms` | `1500` |
| Most pages in one run | `max_pages` | `400` |
| User-Agent | `user_agent` | `skali-crawler/<version> (+<start address>)`; filled in when saved blank, and may be extended with a contact address |
| Content element id (Advanced) | `content_id` | `contentContainer` |
| "Cut at" lines (Advanced): from such a line on, the text is left out | `cut_at` | `Skriv ut`, `Tjäna pengar till föreningen`, `Levererat av` |
| "Remove" lines (Advanced) | `remove` | `×`, `Redigera sidrubrik`, `Spara`, `Avbryt` |

The default sections. There is no catch-all section, so a page that matches no section is not
fetched; an admin adds the patterns of the organization's own teams.

| Section | Patterns | Interval |
|---|---|---|
| News articles | `/*/nyheter/*` | `30d` |
| Calendars | `/kalender`, `/*/kalender` | `1d` |
| News lists | `/nyheter`, `/*/nyheter` | `1d` |
| Fixed pages | `/sida/*` | `7d` |
| Team and start pages | `/`, `/lag`, `/kontakt` | `1d` |

The default excludes leave out the pages about people and those that are no text:

| What | Patterns |
|---|---|
| squad | `/*/truppen*` |
| profiles | `/*/profil/*` |
| statistics | `/*/statistik*` |
| galleries | `/*/bildgalleri*` |
| team month calendars | `/*/kalender/*` |
| single matches | `/*/match/*` |
| activities | `/*/aktivitet/*` |
| forms | `/*/formular/*` |
| obfuscated e-mail links | `/*/znvy*`, `/znvy*` |
| cookie page | `/cookies` |
| technical paths | `/css/*`, `/js/*`, `/libs/*`, `/features/*` |
| a scheme in the path | `*:*` |

Saving refuses an address that is not `http` or `https`, a pattern that does not start with `/`
(`*:*` apart), an unknown interval, and a section without a name or with another's name. Spaces
around values and blank lines are removed.

## Data

In the schema `context`: `source` (one row), `section`, `exclude` and `page`: a page's path on the
site, URL, section, title, Markdown, the SHA-256 of the Markdown, the pages it links to, when the
run that last asked for it started (`fetched`), when the Markdown last `changed`, and its
`status`: `ok` is a page of the library; `gone` (404 or 410) and `redirect` (with where it leads)
hold no text and are kept so that they are not asked for again before they are due.

## Crawling

`skali context crawl --as <email>` crawls the site into the library. Locally:
`just run demo context crawl --as <email>`. It takes `context.configure`.

| Option | Does |
|---|---|
| `--section NAME` | fetches the pages of this section only |
| `--page PATH` | fetches only the page at `PATH`, such as `/sida/1`, due or not; may be repeated |
| `--all` | ignores the intervals |
| `--max N` | fetches at most `N` pages, in place of the source's limit |
| `--dry-run` | only lists what would be fetched, from what the library knows; asks the site for nothing, `robots.txt` neither, and writes nothing |
| `--json` | prints the result as JSON: `new`, `changed`, `unchanged`, `removed`, `errors`, `limit_reached`, and `would_fetch` of a dry run |

How each page went is told on stderr; stdout ends with how many pages were new, changed,
unchanged and removed, and which could not be fetched.

**Which pages.** A run starts at `/` and every page the library knows, and follows the links to
pages of the same site: an address under one of the other addresses counts as the start address,
a slash at the end makes no difference, and addresses with a query and links to files (pictures,
documents, Office files, archives, sound, film) are skipped. A page is fetched when a section has
a pattern for it (the first such section), no exclude does, `robots.txt` allows it, and the
section's interval has run out since it was last fetched (`once`: only the first time). In a
pattern `*` stands for any text, `/` too.

**Removing and moving.** A page that answers 404 or 410 leaves the library, and so does every page
that an exclude or `robots.txt` now leaves out. Of a redirect the page leaves the library, where it leads is
remembered and that page is fetched instead, if it is one to crawl. A redirect that only writes
the same address otherwise, such as with a slash at the end, is followed at once. A page that
cannot be fetched for another reason, or has no content element, is counted as an error and what
the library holds of it stays; the run goes on.

**Page limit.** A run fetches at most the source's "most pages in one run". It then stops and says
so; the next run carries on with what is left.

**Fetching.** The requests carry the source's User-Agent, each page waits the source's pause
first, and a page is given up on after 30 seconds. `robots.txt` is read first and its rules for
`User-agent: *` are followed, with `*` and `$`; the longest rule that matches wins, and of two as
long the one that allows. If `robots.txt` cannot be read (any answer but success), nothing is
fetched or removed.

**Extracting.** The text of the content element becomes Markdown: headings (one level down, so
that `#` is free for the page's title), lists, tables and links as `[text](absolute URL)`. Of a
`mailto:`, `tel:`, `javascript:` or obfuscated e-mail (ROT13 `znvy`) link only the text is kept,
as of a link within the page. Scripts, forms and buttons are left out, as are the "remove" lines
and everything from a "cut at" line on.

## API

Under `/api/modules/context`. Refusals are 400, 401 or 403 with `{"reason": "..."}`.

| Route | Permission | Answers |
|---|---|---|
| `GET /admin/source` | `context.configure` | `200 {"source": null}` before it is set up, else the source |
| `GET /admin/source/defaults` | `context.configure` | `200` with the source a setup starts from, its address and User-Agent blank |
| `PUT /admin/source` with the source | `context.configure` | `200` with the source as stored; `400` with `start_url_invalid`, `other_url_invalid`, `pattern_invalid`, `interval_unknown`, `section_name_empty`, `section_name_twice` or `source_invalid` (not of this shape) |

## Audit

`context.source.updated` when the source is saved.

## Jobs

None.

## Settings

None.

## Pages

In `frontend/` (ADR 0014).

| Route | Tile | Page |
|---|---|---|
| `/context/admin` | `context-admin` | a tab per kind of source, so far Svenskalag: **Set up** before there is one, then the source's settings, the less used ones folded away under "Advanced"; says why a save is refused |
| `/context/search` | `context-search` | says that search is not built yet |

## MCP

None yet.
