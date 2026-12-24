# ADR 0023: Document upload into the context library

- Status: Accepted
- Date: 2026-12-24
- Changes: ADR 0006 (§4 and §5, and what §2b, §7 and the consequences say of them: what an
  upload keeps, who may read a document, how it is sorted and converted, and who may add one),
  ADR 0010 (§5: what the `context` tiles do with documents). See "Edits made in other documents"
  at the end.

## Context

- The context library of the `context` module holds only what the crawler finds on the
  organization's public website (ADR 0010 §5, ADR 0020).
- Much of what an LLM needs to answer well is in files instead: rules, policies, guides, minutes
  meant for everyone, instructions for coaches. The crawler skips links to files, and many of the
  files are not on the website at all.
- ADR 0006 §4 and §5 describe the upload: the original file and every version are kept, each
  document has a visibility, an "allowed for LLM" flag and a kind, and conversion is a job in a
  `worker`. None of it is built. There is no `worker` (ADR 0018), and until login over MCP exists
  every caller is anonymous (ADR 0020 §3).

## Decision

### 1. An admin uploads a file and gets a document

- A **Documents** tab on the `context-admin` tile. An admin picks a file, sees the text converted
  to Markdown, corrects it if needed and adds it to the library. From then on the document is
  searched, listed and read like a crawled page: by the three MCP tools that exist, on the search
  page and by `skali context search`.
- **Every document in the library is for everyone who may read the library.** There is no access
  setting and no switch per document: a document that is not meant for all of them is not
  uploaded. The grant of the `context` tile decides who that is.
- What differs from ADR 0006, for this version:

  | ADR 0006 says | Now |
  |---|---|
  | The original file is stored unchanged | Only the Markdown and the file's name are kept |
  | Old versions are kept | Only the current text is kept |
  | Visibility and "allowed for LLM" per document | Neither: everything in the library is for all who may read it. The `context` tile's grant decides who that is |
  | A configurable list of kinds, and a `kind` filter | A section that the admin types, and the existing `section` filter |
  | Conversion runs as a job in the `worker` | It runs in the request, with limits, because the admin waits for the preview and there is no worker |
  | Spreadsheets, PowerPoint, HTML, images, OCR | Not yet |
  | The permission `context.manage` | The existing `context.configure` |

### 2. Where documents are stored

- In the module's `page` table, marked with where they come from: the site or an upload. They
  share ids, chunks and full-text search with crawled pages, so `get_document` and the search need
  no second path.
- The key of an uploaded document can never look like a path on the site. The name of the uploaded
  file is kept.
- The source address is optional. A document without one has an empty string as `url` in JSON.
- **Everything that belongs to the crawler reads site pages only, by where a page comes from:** the
  pages a run starts from, removals, `skali context status`, deleting the source, and the page
  count in the question asked before that. An unusual key is not enough, since a crawl removes
  pages by their key: the default exclude `*:*` and the rules of `robots.txt` would take an
  uploaded document with them.
- `fetched` is when the file was last uploaded, `changed` when the Markdown last changed. An
  uploaded document is never stale.
- A chunk above a size limit is split at a paragraph. A PDF usually has no headings, so without
  this the whole document is one chunk, and Postgres refuses a `tsvector` above 1 MB.

### 3. Conversion

- One converter interface: bytes and file type in; a suggested title and Markdown, or a reason,
  out.
- The type is decided by the extension of the file's name. Content that is not of that type is
  refused as unreadable.

  | Type | Converted by | What comes out |
  |---|---|---|
  | `.docx`, `.odt` | pandoc | headings, lists, tables and links |
  | `.pdf` | poppler's `pdftotext` | plain text: headings and tables are mostly lost, and the preview says so. A PDF with no text is refused as scanned |
  | `.md` | skali | the text as written, with the changes below. UTF-8 |
  | `.txt` | none | the text, left untouched. UTF-8 |

- In the text of a `.md`, `.docx` or `.odt` file, headings move one level down (`#` is free for the
  title), as for crawled pages; images and raw HTML are removed; and of a `mailto:` or `tel:` link
  only the text is kept.
- The suggested title is the document's own title if it has one, else the file's name without its
  extension. The title of an ODT file also comes out as text; it is not repeated in the Markdown.
- **Limits:** 20 MB per file; 1 MB of converted text; a time limit; a memory limit for pandoc.
- **Large texts.** Converted text over 1 MB is refused at convert, with its own reason. Adding and
  changing accept a body that holds a text up to that limit (JSON escaping makes the body larger
  than the text) and refuse a larger text with the same reason.
- **One conversion at a time per running program.** A second one waits its turn, and gets a "busy"
  reason if the wait gets too long.
- pandoc runs with `--sandbox`, so that a file cannot make it read other files or the network. No
  file is left behind after a conversion.
- The text of a document is never logged (ADR 0009).
- pandoc and poppler are added to `scripts/setup.sh`, to CI where the tests need them, and to the
  program image. If one is missing, only the types that need it are refused, with a reason that
  says the server lacks the converter.

### 4. Adding, changing, replacing and deleting

- **Upload:** convert, then preview. Nothing is stored until **Add to library**. One file at a
  time.
- **The preview** has a title (required), a section (required), a source address (optional, `http`
  or `https`) and the Markdown in a field that can be edited. It says: "Everyone who may read the
  library can read this document, and so can their LLM." It does not claim who that is at the
  moment.
- **The section field** starts as "Documents", with the sections that documents already use as
  suggestions. If the crawler already has a section of that name, the field starts blank.
- **A section belongs to the crawler or to documents.** A document with the name of a section of
  the crawler is refused, and saving the source with a section name that a document uses is
  refused too. Only the current sections of the crawler source count.
- **Edit:** the same form for a document in the library.
- **Replace with a new file:** converts the file and shows the preview with title, section and
  address kept. It says that hand edits to the old text are lost. The id stays the same.
- Uploading a file with the same name as a document's file offers to replace that document or to
  add the file as a new one.
- **Delete:** after a question that names the document.
- **Audit:** `context.document.added`, `context.document.updated`, `context.document.replaced` and
  `context.document.deleted`, with the id and title, never the text.

### 5. Routes, tools and pages

- The routes all take `context.configure`:

  | Route | Does |
  |---|---|
  | `POST /admin/documents/convert` | takes the file, gives title and Markdown, stores nothing |
  | `GET /admin/documents` | the list, without text |
  | `POST /admin/documents` | adds a document |
  | `GET /admin/documents/{id}` | one document with its text |
  | `PUT /admin/documents/{id}` | changes or replaces it |
  | `DELETE /admin/documents/{id}` | deletes it |

- **None of this is added to the module contract** (ADR 0012). The convert route takes a larger
  body than the server's default, for that route only; the module reads it with its own limit
  rather than the contract getting a setting for it. A change of the contract would need its own
  decision. `@skali/client` can send a file to a module's route and read the answer.
- **MCP:** no new tools and no new arguments. The descriptions of the three tools and the default
  server instructions say that the library holds web pages and uploaded documents, and that the
  source to give is the URL, or without one the document's title and the date it was changed.
  `get_document` heads the text in the same way. Instructions an admin has saved are not changed.
- **Pages:** the Documents tab lists the documents by section, with title, file name and changed,
  and works without a source of the crawler. The Pages tab shows crawled pages only, so that each
  thing has one place. The search page and the reader show uploaded documents too: "Uploaded" in
  place of "Fetched", a source link only when there is an address, and no freshness mark.

## Trade-offs

- **The original file is not kept.** A better converter later means uploading the file again, and
  nobody can get the file back from skali.
- **No old versions.** A replaced or edited text is gone.
- **One access for the whole library.** Documents that only some may read (board, members) need
  login over MCP and a new decision on access per document. They are deferred, not decided away.

## Example

Example Club uploads its membership rules as a Word file. The admin reads the preview, fixes one
table and adds it under "Documents". A member asks an LLM when the fee is due; it finds the rules
with `search_context` and answers with the document's title and the date it was changed, since no
address was given. A crawl the next night leaves the document as it was. In the autumn the admin
replaces it with the new edition: the id stays, and the old text is no longer found.

## Consequences

- Positive: the organization's own files reach any LLM, and search, MCP and permissions work for
  them without a second path.
- Positive: an admin sees the text before anyone's LLM does.
- Positive: nothing new to store besides rows in the database: no files, no volume, no job.
- Negative: an upload puts a document in front of everyone who may read the library, which may be
  the public. The sentence in the preview is the only guard.
- Negative: the server and the program image need pandoc and poppler.
- Negative: a conversion holds its request open, and only one runs at a time.
- Negative: a PDF often needs fixing by hand.

## Edits made in other documents (2026-12-24)

- ADR 0006: header line; notes "revised by ADR 0023" at §2b, §4 (who sets it up, the pipeline,
  what MCP exposes), §5, §7 and the consequences. §5 on module data and on sensitive personal
  data is not changed.
- ADR 0010: header line; §5, the `context` row of the table, and the note under it on brand
  material, which is a section and not a kind.
