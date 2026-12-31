# Module: context

A library of the organization's own pages and documents in Markdown, filled by a crawler of its
Svenskalag website and by the files an admin uploads, and read by an LLM over MCP (ADR 0006,
0010, 0020, 0023).

So far the module has its three tiles, the settings of the Svenskalag source, commands that
crawl the site into the library, show how it stands and search it, Crawl now on the Svenskalag
tab, a Pages tab that shows what was fetched, a [Documents](#documents) tab, a search page, MCP tools that search, list and read
it, and a [scheduled crawl](#scheduled-crawl) on `skali tick`.

## Tiles

| Id | Title | Icon | Page | Who gets it by default |
|---|---|---|---|---|
| `context-admin` | Context settings | `library` | `/context/admin` | admins only; hidden |
| `context-search` | Context search | `search` | `/context/search` | admins only, until an admin grants it |
| `context` | Context library | `book-open` | none: access only | admins only, until an admin grants it; it may be granted to the public |

## Actions and permissions

| Action | Allows | Rule | Tile |
|---|---|---|---|
| `context.configure` | set up the source, crawl and see the status | logged in | `context-admin` |
| `context.search` | search the library | logged in | `context-search` |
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
| Content element ids (Advanced), tried in order | `content_ids` | `contentContainer`, `siteCol` |
| "Cut at" lines (Advanced): from such a line on, the text is left out | `cut_at` | `Skriv ut`, `Tjäna pengar till föreningen`, `Levererat av` |
| "Remove" lines (Advanced) | `remove` | `×`, `Redigera sidrubrik`, `Spara`, `Avbryt` |

The default sections. There is no catch-all section, so a page that matches no section is not
fetched; an admin adds the patterns of the organization's own teams. Their names and
descriptions are offered in the language in force, here in English; what an admin saves is kept
as written.

| Section | Patterns | Interval |
|---|---|---|
| Fixed pages | `/sida/*` | `7d` |
| Team and start pages | `/`, `/lag`, `/kontakt` | `1d` |

The default excludes leave out the pages about people, the news, the calendars and
what is no text. News and dates are soon out of date, and Svenskalag has feeds for them: RSS and
iCalendar. A source that is already saved keeps its own sections and excludes until an admin
changes them:

| What | Patterns |
|---|---|
| squad | `/*/truppen*` |
| profiles | `/*/profil/*` |
| statistics | `/*/statistik*` |
| galleries | `/*/bildgalleri*` |
| calendars | `/kalender`, `/*/kalender`, `/*/kalender/*` |
| single matches | `/*/match/*` |
| activities | `/*/aktivitet/*` |
| forms | `/*/formular/*` |
| news | `/nyheter`, `/*/nyheter`, `/*/nyheter/*` |
| obfuscated e-mail links | `/*/znvy*`, `/znvy*` |
| cookie page | `/cookies` |
| technical paths | `/css/*`, `/js/*`, `/libs/*`, `/features/*` |
| a scheme in the path | `*:*` |

**Delete source**, at the end of the tab, deletes the source with its sections, excludes, and
every page and chunk fetched from it, after a question that says how many pages of the library go
(those with status `ok`). Uploaded [documents](#documents) stay. The tab then offers **Set up** again. The run history is kept. While a
crawl is running nothing is deleted.

Saving refuses an address that is not `http` or `https`, a pattern that does not start with `/`
(`*:*` apart), an unknown interval, and a section without a name, with another's name or with the
[name of a document's section](#documents). Spaces
around values and blank lines are removed.

## Documents

On the Documents tab of `context-admin` an admin uploads a file, sees its text, corrects it and
adds it to the library. From then on it is searched, listed and read like a crawled page, and the
admin can edit it, [replace](#replacing) its file or delete it. The tab needs no Svenskalag source. **Everyone who may read the library can read a document, and so can
their LLM**; the preview says so.

**Converting** stores nothing. The type is decided by the extension of the file's name.

| Type | Text | Suggested title |
|---|---|---|
| `.docx`, `.odt` | read by [pandoc](#the-converter): headings move one level down, lists, tables and links are kept, images and raw HTML are left out, underlined text is plain text, [footnotes and endnotes](#footnotes) stay with what refers to them, and of a `mailto:` or `tel:` link only the text is kept. A table is written with one line a cell and its first row as the head; a cell that spans others leaves them empty | the paragraph in the style "Title", else the title among the file's properties, else the file's name without extension; a title that begins the text is not repeated in it |
| `.pdf` | read by [pdftotext](#the-converter), as plain text: headings and tables are mostly lost, and the preview says so. What Markdown would read as a mark is written with a backslash before it, page breaks and [page headers and footers](#headers) are left out, and links are not treated as in the other types | the document's own title, else the file's name without extension |
| `.md` | as written, but headings move one level down (`#` is free for the title), of a `mailto:` or `tel:` link only the text is kept, and images and raw HTML are removed | its first `#` heading, else the file's name without extension |
| `.txt` | left untouched | the file's name without extension |

`.md` and `.txt` files are UTF-8.

### What comes out of a PDF

<a id="headers"></a>**Headers and footers.** A line is left out when it is the outermost one, at
the top or at the bottom, of every page with text, the first apart, and there are at least three
such pages; up to three lines at each edge. The lines have to be the same, but for page numbers: a
number that goes up with the pages, after the word "page", "p", "sida" or "sid", or in a line with
no other words ("3", "- 3 -", "3 of 4"). What the rest of the text does not say is not lost: a
header is said once before the text, a footer once after it. Where something was left out at a page
break, a sentence that runs over it reads on.

Losing text is worse than keeping a header, so these stay, and the admin takes them out in the
preview:

- those of a PDF of one or two pages, or on fewer than three pages
- those that are missing on a page after the first, such as on a last page without a footer
- those that differ between left and right pages or from chapter to chapter
- a page number beside other words than those for page, as in "Handbook 3"
- those that `pdftotext` does not put first or last on the page, as can happen when a header or
  footer has parts beside each other

Also to look for:

- **A line of the text can be taken for a header** if the same line begins, or ends, all those
  pages. It is then taken off them; the text still says it, though maybe only once.
- **A hyphen at a line end is lost** when `pdftotext` joins the two halves of the word, also when
  it belongs to the word: "first-" and "aid" become "firstaid", which a search for "first-aid" does
  not find. The text alone does not tell such a hyphen from one that only divides a word.
- **The title is the file's name** when the PDF has no title of its own, also when the first page
  has a clear heading.

### The converter

Word and ODT files are read by pandoc, and PDF files by `pdftotext` and `pdfinfo` of poppler;
`just setup` installs both. A program gets the file through a pipe, never by its name, and no
file is written. pandoc runs with `--sandbox`, so a file can make it read neither other files nor
the network; the programs of poppler are started by `prlimit` (util-linux), which limits their
memory. Nothing of a document is logged.

| Limit | Is |
|---|---|
| Time a conversion may take | 60 seconds |
| Memory a converting program may use | 512 MiB |
| Conversions at a time, in one running program | one; a second one waits up to 30 seconds |

A server without pandoc refuses `.docx` and `.odt` files, one without poppler refuses `.pdf`
files, and both take the others. A PDF of scanned pages has no text and is refused: there is no
OCR.

**The preview** has a title (required), a section (required; it starts as "Documents" in every language, since it is stored, or
blank if the crawler has a section of that name, and the sections of the documents are suggested), a source
address (optional, `http` or `https`) and the text.

<a id="footnotes"></a>**Footnotes and endnotes** of a Word or ODT file are marked `[^1]`, numbered
in the order they are referred to. What a note says follows as one line, `[^1]: ...`, right after
the paragraph, heading or table that refers to it, so that it is found under the same heading; a
note in a list stays in its item. A note of the title is written as text at the start.

**Headings made with bold text** in a Word or ODT file, without a heading style, stay bold text and
belong to the section above: the file does not say that they are headings. Use heading styles in
the file, or write `## ` before such a line in the preview.

**Editing.** **Open** on a document shows it in the same form, with its title, section, address
and text. **Save changes** is checked as adding is. The id stays, the search follows at once, and
`changed` moves only when the Markdown differs; when the file was uploaded (`fetched`) and its name
stay.

<a id="replacing"></a>**Replacing.** A new edition of a file takes the place of the old, so that an LLM never finds both.
**Replace with a new file**, on an opened document, converts the file as above and shows the preview
with the document's title, section and address kept, and says that changes made by hand to the old
text are lost. Nothing changes until **Replace document** is pressed; a file that cannot be converted
is refused with its reason. The id stays and the search follows at once. The file name becomes the
new file's and `fetched` is moved to now, also when the text is the same; `changed` moves only when
the Markdown differs.

Choosing a file under **Add a document** whose name is that of a document's file asks what to do:
replace that document, or add the file as a new one. Several documents may have a file of the same
name; each is named by its title, section and date, and can be chosen. Names are compared as written.

**Deleting.** **Delete document**, under that form, asks first, naming the document. It then
leaves the library with its chunks: it is no longer found, listed or read. This cannot be undone.

The routes of documents change and delete uploaded documents only; the id of a crawled page is
answered as not found.

**Section names.** A section is either the crawler's or the documents'. A document cannot be
added or saved with the name of a section of the source, and the source cannot be saved with a
section name that a document has. Only the source's sections as they are now count, not old names
that crawled pages may still have. Names are compared as written, without the space around them.

**Limits**, and the reasons of the refusals:

| Refused | Reason |
|---|---|
| Another type | `file_type_unknown` |
| A file over 20 MB | `file_too_large` |
| A file that is not UTF-8 | `file_not_utf8` |
| A text file with a NUL byte; a Word, ODT or PDF file that is broken or not of its type; a PDF that needs a password | `file_unreadable` |
| A PDF without text, as scanned pages are | `file_scanned` |
| A conversion that takes too long | `conversion_too_slow` |
| A conversion that runs out of memory | `conversion_out_of_memory` |
| A conversion that waits too long for the one before it | `converter_busy` |
| A Word or ODT file on a server without pandoc, a PDF on one without poppler | `converter_missing` |
| A text over 1 MB, converted, added or saved | `text_too_large` |
| No title, no section | `title_missing`, `section_missing` |
| An address that is not `http` or `https` | `url_invalid` |
| A section name that the source has | `section_name_taken` |

**The crawler leaves documents alone.** A crawl, the excludes and `robots.txt`, deleting the
source, `skali context status`, the count of pages asked about before deleting, and the Pages tab
are about pages of the site only. A document is never stale.

## Data

In the schema `context`: `source` (one row), `section`, `exclude`, `page` and `chunk`. Of a page
`page` holds its id, path on the site, URL, section, title, Markdown, the SHA-256 of the Markdown,
the pages it links to, when the run that last asked for it started (`fetched`), when the Markdown
last `changed`, and its `status`: `ok` is a page of the library; `gone` (404 or 410) and
`redirect` (with where it leads) hold no text and are kept so that they are not asked for again
before they are due. `chunk` holds what is searched, see below.

`origin` of a page is `site` or `upload`. An uploaded document is a row of `page` too: its `path`
is `upload:` and a random id, which no path on the site is, its `url` is the source address or
empty, `file_name` the name of the uploaded file, `fetched` when it was uploaded and `changed`
when its Markdown last changed. The original file is not kept.

`run` holds the last 20 crawl runs: start, end, who started it (a user's id, or none for skali
itself), `status`, the counts of new, changed, unchanged and removed pages, the errors, and of a run that
is going the pages fetched, the queue left and the current page.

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

**Which pages.** A run starts at `/` and every page of the site the library knows, and follows the links to
pages of the same site: an address under one of the other addresses is a page of the same site,
a slash at the end makes no difference, and addresses with a query and links to files (pictures,
documents, Office files, archives, sound, film) are skipped. A page is fetched when a section has
a pattern for it (the first such section), no exclude does, `robots.txt` allows it, and the
section's interval has run out since it was last fetched, or runs out within ten minutes, so that
a daily run that starts a little early misses nothing (`once`: only the first time). In a
pattern `*` stands for any text, `/` too.

**At which address.** The start page is asked for at the start address. A page that a link or a
redirect of the run leads to is asked for at the address of the page that has the link, or at the
one the redirect names; a link that spells out another of the addresses counts as one to that
page's own. A page that the run has found no link to yet is asked for where the start page was
found: the start address, or the other address it redirects to. `robots.txt` is read from the
start address, or where its own redirect leads, and its rules hold for every address.

**Removing and moving.** A page that answers 404 or 410 leaves the library, and so does every page
that an exclude or `robots.txt` now leaves out. Of a redirect the page leaves the library, where it leads is
remembered and that page is fetched instead, if it is one to crawl. A redirect that only writes
the same address otherwise, such as with a slash at the end, is followed at once. A page that
cannot be fetched for another reason is counted as an error and what
the library holds of it stays; the run goes on.

**A start page that leads away.** When the start page `/` redirects to another website, that is,
to an address that is neither on the start address nor on one of the other addresses (`www.` and
`https` count as another one), the run stops as `failed`. Its reason names the address, and says
to use it as the start address or to add it to the other addresses; `skali context crawl` says the
same. No other page is asked for, and what the library holds stays.

**A new start address.** When the start address moves to another website, what is remembered of
the old one no longer counts as fetched: the next crawl fetches the start page and the pages it
knows, without waiting for their intervals. The pages stored from the old website are kept until a
crawl replaces them, or finds them gone or moved. A change of only the path, or of a slash at the
end, makes no page due.

**Page limit.** A run fetches at most the source's "most pages in one run". It then stops and says
so; the next run carries on with what is left.

**Fetching.** The requests carry the source's User-Agent, each page waits the source's pause
first, and a page is given up on after 30 seconds. `robots.txt` is read first and its rules for
`User-agent: *` are followed, with `*` and `$`; the longest rule that matches wins, and of two as
long the one that allows. A redirect of `robots.txt` within the start address and the other
addresses is followed; one to another website fails the run as a start page that leads away does.
If `robots.txt` cannot be read (any other answer but success), nothing is fetched or removed.

**Runs.** Every crawl is recorded as a run; a dry run is not. Only one run goes at a time: while
one is going another is refused with "a crawl is already running" (a Postgres advisory lock). The
counts, the errors and how far it has come are written as the run goes. Its `status` is `running`, `done`,
`done_with_errors` (some pages could not be fetched or read), `failed` (the run stopped, for
instance on an unreadable `robots.txt`, or it had errors and no page was new, changed, unchanged or
removed: "every page failed"; the reason is the last of its errors) or `interrupted`: a
run that is recorded as running while none holds the lock, because of a restart for instance. It
has no end, and the pages it fetched stay. A crawl that is refused before it starts, such as for
an unknown section, is no run.

**Extracting.** The content element of a page is the first of the listed ids that it has, else
its `<main>`, else its `<body>`; no page fails for lacking one. On a page with more than one
column only the main one (class `colMid`) is read, whatever the club has beside it. Its text becomes Markdown: headings (one level down, so
that `#` is free for the page's title), lists, tables and links as `[text](absolute URL)`. Of a
`mailto:`, `tel:`, `javascript:` or obfuscated e-mail (ROT13 `znvy`) link only the text is kept,
as of a link within the page. Inside it these are left out, with all that
is in them: scripts, forms, buttons and selects; `nav`, `header`, `footer` and `dialog`; an
element with the role `navigation` or `dialog`; and Svenskalag's menu and login containers, told
by an id or class that starts or ends with `menu`, `login` or `modal`; and what Svenskalag puts
around a page's text, told by its class: the banner with the club's and team's name
(`header-desktop`) and the footer (`footer-footer`). These
are fixed rules, not settings of the source. A form around the content element
changes nothing. When `<main>` or `<body>` is read, a form that holds most of its text, as the
one around a whole ASP.NET page does, is read like any other element. The "remove" lines are
left out too, and everything from a "cut at" line on. A line is compared as plain text, so one
that is a link matches as well.

**Titles.** The title of the start page `/` is the site's name, its `og:site_name`, else its
`<title>`: it has no heading of its own, only those of its news. Any other page's title is its
heading: the text of its `pageTitle` element (by id or class),
also one in a `header`, else of the first `h1` in the content element. Only a page without either
gets its `<title>`, which on Svenskalag is the same on every page.

**Crawl now.** On the Svenskalag tab, **Crawl now** starts a run like `skali context crawl`, with
"Everything" as `--all`. The request answers at once and the run goes on in the program. It takes
`context.configure`.

While a run is going the button is off and reads "Crawling…", and the tab shows the pages fetched,
the pages left in the queue (found so far and still to be fetched: in a section, not left out and
due, or all with "Everything"), the elapsed time and the current
page. It reads them from the run's record every 1.5 seconds, so a reload or another admin sees the
same; when no run is going it looks every 10 seconds for one started elsewhere. The latest run's
result stays until the next one: done with its counts, done with page errors with the list,
failed with the reason (and "Nothing changed" when no page was stored or removed) and the list, or
interrupted. A list of page errors is folded under its count, and shows the first 20 and how many
more there are. The status marks use the theme's roles: secondary, accent, danger and neutral. "Run
history" lists the runs that are kept, each as "Started by" the display name of the user who
started it, "a deleted account" ("ett raderat konto" in Swedish) when that account is deleted, or
"Started by skali".

## Scheduled crawl

`skali tick` crawls the site as the system, like `skali context crawl` without options, so only the
pages that are due are fetched. The run is in the run history with no user, and is not audited.

A tick with nothing to do records no run, so that frequent ticks do not push the real crawls out of
the history; it logs that nothing was due. That is the case when `robots.txt` can be read, no page
of the library is now left out by it or by an exclude, and no page a crawl would come to is due,
counting the pages not yet known that stored pages link to. `robots.txt` is read on every tick.
While it is being read a crawl is already refused as running, though no run is shown.

A run that fails is recorded as failed and the tick still succeeds. While
a crawl is going the tick starts none, and without a source it does nothing; both succeed. The
source's page limit holds: what is left is fetched by the next run.

## Status

`skali context status --as <email>` shows the last run and, for each section, the pages the
library holds, when the one fetched longest ago was fetched and how many are due: those a crawl
starting now would fetch again. It takes `context.configure`. The last run is told with the
display name of who started it, or "the system". With `--json`: `last_run` (`null`
before the first; `id`, `started`, `ended`, `started_by`, `status`, `new`, `changed`,
`unchanged`, `removed`, `errors`, and `progress` of a run that is going) and `sections` (`name`, `pages`, `oldest_fetch`, `due`).

## Search

A page is split into chunks at its `##` and `###` headings, with what comes before the first
heading as a chunk of its own. A part of more than 20 000 bytes is split further, at a paragraph,
else at a line, else between words, so that also a long text without headings can be searched; a
heading line of more than 1 000 bytes is read as text. A chunk keeps the page's title and the headings it is under, and a
link's text without its address. A page's chunks are written anew when the crawl stores it, and a
document's when it is added or saved.

The search is Postgres full-text search with the `swedish` configuration, so that "avgift" finds
"avgifterna". The query is read as on the web: all words must match, `"a phrase"`, `or` and
`-word` work. A match in a title or heading ranks above one in the text; of equal matches the more
recently changed page comes first. Only pages with status `ok` are found.

The search page's extracts are plain text: the chunk's Markdown is read and its marks are left
out, before the extract is cut from it, so that no half of a link or of a table row is left. A
link and a picture keep their words, a table its cells, and a numbered list its numbers. What only
looks like Markdown, such as `snake_case` or `2 * 3`, stays. The command and MCP give the extract
in Markdown, as written.

`skali context search "<query>" --as <email>` prints the hits. It takes `context.search`.

| Option | Does |
|---|---|
| `--section NAME` | searches the pages of this section only |
| `--max N` | gives at most `N` hits; 8 without it, and never more than 20 |
| `--json` | prints the hits as a JSON list |

A hit is a chunk: its page's `id`, `title`, `heading_path`, an `extract` of the text around the match,
the page's `url`, `fetched`, `changed`, `stale` when the page was fetched more than twice its
section's interval ago, and `uploaded` when it is an uploaded document, whose `fetched` is when
it was uploaded. A page of a section that is fetched `once`, or that is no more, is never
stale, and neither is an uploaded document. The `url` of a document without a source address is an
empty string.

Printed for a reader, a hit of an uploaded document says "uploaded" in place of "fetched", and
has no line for an address it does not have.

## API

Under `/api/modules/context`. Refusals are 400, 401, 403, 413, 415 or 429 with `{"reason": "..."}`.

| Route | Permission | Answers |
|---|---|---|
| `GET /admin/source` | `context.configure` | `200 {"source": ..., "page_count": n}`: `source` is `null` before it is set up, `page_count` the pages of the site in the library |
| `DELETE /admin/source` | `context.configure` | `204`; `400` with `no_source`; `409` with `crawl_running` |
| `GET /admin/source/defaults` | `context.configure` | `200` with the source a setup starts from, its address and User-Agent blank |
| `POST /admin/crawl` with `{"all": bool}` | `context.configure` | `202 {"run": id}` at once; `400` with `no_source`; `409` with `crawl_running` |
| `GET /admin/runs` | `context.configure` | `200 {"now": ..., "runs": [...]}`, the latest first; each run as `last_run` of the status, one that a user started also with `started_by_name` (the display name, or `a deleted account` in the language in force), a going one with `progress`: `fetched`, `queue_left`, `current_page` |
| `GET /admin/pages` | `context.configure` | `200 {"pages": [...]}`, by section and title, only pages of the site with status `ok`: `id`, `title`, `url`, `section`, `fetched`, `changed`, `uploaded`, and `status`: `current`, or `stale` by the rule of a [search](#search) hit |
| `GET /admin/pages/{id}` | `context.configure` | `200` with the page as in the list and its `markdown`; `404` with `no_page` |
| `POST /admin/documents/convert?name=` with the file as the body | `context.configure` | `200 {"title": ..., "markdown": ...}`, nothing stored; `400` or `413` with a reason of [documents](#documents), `415` with `converter_missing`, `429` with `converter_busy`. At most 20 MB |
| `GET /admin/documents` | `context.configure` | `200 {"documents": [...]}`, by section and title, without text: `id`, `title`, `section`, `file_name`, `changed` |
| `POST /admin/documents` with `{title, section, url, markdown, file_name}` | `context.configure` | `201 {"id": n}`; `400` or `413` with a reason of [documents](#documents). The body may be 6 MB and more, as JSON writes a text of 1 MB longer |
| `GET /admin/documents/{id}` | `context.configure` | `200 {title, section, url, markdown, file_name}`; `404` with `no_document`, also for a crawled page |
| `PUT /admin/documents/{id}` with the same body | `context.configure` | `200 {"id": n}`; `400` or `413` as for adding; `404` with `no_document`. `file_name` and `fetched` are not changed |
| `PUT /admin/documents/{id}?replace=true` with the same body | `context.configure` | the same, but [replaces](#replacing) the file: `file_name` is the body's and `fetched` is now |
| `DELETE /admin/documents/{id}` | `context.configure` | `204`; `404` with `no_document` |
| `GET /search?q=` | `context.search` | `200 {"hits": [...]}`: the hits of the [search](#search), one per page (its best chunk), at most 20; none without `q`. Each `extract` is [plain text](#search) |
| `GET /pages/{id}` | `context.search` | as `GET /admin/pages/{id}` |
| `PUT /admin/source` with the source | `context.configure` | `200` with the source as stored; `400` with `start_url_invalid`, `other_url_invalid`, `pattern_invalid`, `interval_unknown`, `section_name_empty`, `section_name_twice`, `section_name_of_documents` or `source_invalid` (not of this shape) |

## Audit

`context.source.updated` when the source is saved, `context.source.deleted` when it is deleted
(with `pages`, how many the library lost), `context.document.added` when a document is added
(with its `id` and `title`, never the text), `context.document.updated` when one is saved,
`context.document.replaced` when its file is replaced and `context.document.deleted` when one is
deleted (the same details), and `context.crawl.started` when a person
presses Crawl now (the run's id and whether "Everything" was chosen). A crawl from the command
line or by `skali tick` is in the run history only.

## Jobs

One, run by `skali tick`: the [scheduled crawl](#scheduled-crawl).

## Settings

None.

## Pages

In `frontend/` (ADR 0014).

The texts of Context settings and the search page are in `frontend/src/texts/`, one file per
language, in English and Swedish (ADR 0032). `en.ts` is the master; `index.ts` joins them as
`contextTexts`; `usualSection` beside it is the stored name of the section a new document starts
in, the same in every language. What the library holds, and what has been written, is shown as it is stored, and
the search is Swedish in either language.

| Route | Tile | Page |
|---|---|---|
| `/context/admin` | `context-admin` | a tab per kind of source, so far Svenskalag: **Set up** before there is one, then **Crawl now** with the latest run and the run history, then the source's settings, the less used ones folded away under "Advanced", and **Delete source**; says why a save is refused. A Pages tab lists every page of the library by section, with its title, URL, fetched, changed and status ("Up to date" or "Stale"), read again every 10 seconds; a page opened there shows its Markdown beside its source URL, section, dates and status. It has no search box. A Documents tab has the file field, the documents by section with title, file name, changed and **Open**, and in their place the preview of a chosen file or the opened document, with **Replace with a new file** and **Delete document**; before the preview, the question what to do with a file whose name is taken |
| `/context/search` | `context-search` | a search box; the matching pages, each once with its best chunk (as `search_context` over MCP), with title, heading path, extract, source URL, fetched, changed and a "Stale" mark, at most 20; a hit opened shows the page's Markdown as on the Pages tab. The address holds the words and the open page (`?q=…&page=<id>`), so that it can be linked and reloaded. A search for other words is a new step in the browser's history, so that Back and Forward go between searches; words submitted while a search runs take its place. A user who may not search is refused when the page opens. An uploaded document has "Uploaded" in place of "Fetched", its address as a link only if it has one, and no freshness mark, both as a hit and opened |

## MCP

Three tools, all read-only and all taking `context.read` (ADR 0020). Login over MCP is not there
yet, so an LLM gets them when the `context` tile is granted to the public and an admin has turned
on MCP and anonymous access. The library holds web pages and uploaded documents, and the source
to give is the URL, or without one the document's title and the date it was changed; the tools'
descriptions and the server instructions' template say so (instructions an admin has saved are
kept as they are). Only pages with status `ok`, uploaded documents among them, are searched,
listed or read.

| Tool | Arguments | Gives |
|---|---|---|
| `search_context` | `query`, `section?`, `limit?` | the hits of the [search](#search), as a JSON list, one per page: its best chunk. `limit` counts pages: 8 without it, never more than 20 |
| `list_documents` | `section?` | a JSON list of the pages, by section and title: `id`, `title`, `url`, `section`, `fetched`, `changed`, `uploaded`. Without a source address `url` is an empty string |
| `get_document` | `id` (of a hit or a listed page; a number or a string of digits) | the page's Markdown, headed by its title, source URL and the days it was fetched and changed; an uploaded document by its title, its source URL if it has one, and the days it was uploaded and changed. A long page comes in parts |

How to check the tools with real clients, and the quirks of each: [MCP clients](../../docs/mcp-clients.md).
