# ADR 0032: The language of the interface, and text files for it

- Status: Proposed (the developer decides; see "For the developer to decide")
- Date: 2026-12-27
- Changes: ADR 0005 (§2: the module id is no translation namespace; §3: a tile's title and
  description; §4: no translation function; §7: where the language is chosen; §12 and §13: text
  files), ADR 0006 (§4: the library has a language of its own), ADR 0012 (§2: the context gives the
  language), ADR 0014 (a tile's text files, and the lint rule), ADR 0017 (the panel config gives a
  starting language). See "Edits made in other documents" at the end.

## Context

- skali is for organizations that do not work in English, but every text in the panel, the admin
  interface, the kit and the tiles is written in English inside the pages. There is no language
  setting. Dates are fixed to British English in some places and follow the browser in others, and
  names are sorted without a chosen language.
- ADR 0005 describes translation files in each tile's backend. Since then the frontend has become
  one React app with the tiles built in (ADR 0010, ADR 0014), so almost all texts are in the
  frontend.
- skali now writes to people by mail (ADR 0031): the `calendar` tile mails the weekend post every
  week. That mail, the post text and the picture are written in Swedish in the tile's Rust code,
  whatever the deployment is.

## Decision

Parts marked **Proposal** were not settled when the language work was planned (issue #350).

### 1. One language per deployment

- skali ships **English and Swedish**.
- A deployment has **one language in force**: the admin's stored choice, else the panel config's
  language, else English. A stored language that the build no longer has counts as no choice.
- The panel config (ADR 0017) may give the **starting language**. It is optional. A value skali
  does not know stops the build with the config's usual error.
- An admin changes it in the admin interface, where each language is listed by its own name. The
  page reloads in the new language; others see it at their next page load. A member is offered no
  choice, and a change by one is refused.
- The choice is stored **apart from the theme**, so that "Reset to defaults" leaves it alone. A
  change is audited with the new language. An unknown language is refused with a reason and nothing
  is stored.
- **Proposal 4:** the choice is on the **General** page, beside the timezone (ADR 0030). The plan
  was the Theme page, from before there was a General page.
- **Proposal 5:** as for the timezone, there is also a command,
  `skali settings language [<name>] --as <admin>`.
- The public theme answer, which every page fetches before it is drawn, also gives the language in
  force. No further request is needed.

### 2. Texts are typed text files

- Each module keeps its texts in **one file per language** in its frontend, and one place joins
  them. A page asks for a text by name, only through that place. A text with a number in it is a
  small function, so that every language follows its own plural rules.
- The **kit** and **each tile** keep one file per language. The **panel app** keeps one folder per
  area, `frontend/ui/src/texts/<area>/{en,sv,index}.ts`, so that work done side by side does not
  meet.
- **English is the master.** English and Swedish must be complete: a missing, extra or misspelt
  text, or a wrong value, is a type error, and the type check is part of lint and of the build.
- **A further language may be incomplete**; English is used for each text it lacks. It is added by
  a file per module and by registering it, with no page changed.
- **A tile may have one language only**, which is then shown whatever the setting is. This is for a
  customer's own tiles, and is a form of its own, so that a half-finished pair is not mistaken for
  it. `just test` checks that skali's own tiles have both.
- Outside a browser, as in unit tests, the language is English.
- The server and the kit both know the languages, and the existing check of a built variant's pages
  also checks that the two lists agree.
- `just new-tile` makes a tile with its text files: **both languages in skali**, and the
  **one-language form in a variant repo**.

### 3. The app is loaded after the language is known

- The page fetches the theme and the language, puts both on the page, the page's stated language
  included, and then loads the app and draws it. A text asked for before that is an error, not a
  wrong language.
- When the server cannot be asked, the page uses the panel config's language, which the build
  writes into the start page, else English.

### 4. Dates, numbers and names

- The kit has helpers that write a date or a number, and compare two names, in the language in
  force. English keeps the British date style. In Swedish, names sort with Å, Ä and Ö last.
- **Users are sorted by the name shown, and groups by title**, in the chosen language.
- A list that is one day paged by name is sorted by the database, with a Swedish collation.

### 5. Tile titles and descriptions

- A tile keeps its plain title and description, and can give them in any number of languages
  beside. The server picks by the language in force, and uses the plain one when that language is
  missing. The command line keeps the plain title; the build's description lists every language.

### 6. What lint refuses

- Lint refuses text a user would read or hear when it stands outside a text file: text in the page,
  attributes such as labels, placeholders, titles and alternative texts, the kit's own text
  properties, and sentences kept in constants. It also refuses writing dates and numbers, and
  comparing names, without the kit's helpers. Tests are not checked.
- The pages not yet moved are on a list, ESLint's built-in suppressions with a count per file, that
  can only get shorter. `just fmt` shortens it. An option of the lint script creates it once, also
  in a variant repo.
- Its limit: replacing one written-in text by another keeps the count and passes. A longer list
  shows in review.

### 7. Texts that skali writes on the server

Mail is the first text that skali writes for a person outside a page.

- **Proposal 1:** what skali writes for people to read, a mail above all, is in **the language in
  force when it is written**. It is not chosen per recipient: a recipient of the weekend post is a
  plain address, and skali has no language per user.
- **Proposal 2:** there is **no translation function** in the context. The context gives the
  language only, `Ctx::language()`, as it gives the timezone (ADR 0030): a type of skali's own that
  only the server makes. A module keeps its server texts in its backend as **typed Rust, one value
  per language**, so that the compiler refuses a missing English or Swedish text. A further
  language may take English for what it lacks. A module with one language only does not ask. The
  platform's own mails (invitations, password links; ADR 0031 §5) do the same in the server.
- **Proposal 3:** the **weekend post** follows the language in force: the mail, the names of days
  and months in the post text and the picture, and the templates and the subject as long as none is
  saved. What an admin has saved is shown as written. This is built after the language setting, as
  an issue of its own; until then the post stays Swedish.

### 8. The library has a language of its own

- The language of the context library, which its search depends on, is **separate from the
  interface's**: an English interface over a Swedish site must still find Swedish word forms. Search
  stays Swedish for now; a setting comes later.

### 9. What stays English, and what stays as written

- Code, comments, commits, documentation, API answers, logs and command-line output are English, as
  are the descriptions of MCP tools. Only the text files, the server's texts of §7, and the titles
  and descriptions of tiles hold other languages.
- The server keeps answering a refusal with a reason, which the page turns into text.
- What people write and what a crawler or a calendar feed gives is shown as written, and so are the
  panel's name, header and section titles in the panel config, which are in one language.
- The error of a failed sync or crawl is stored in English and shown as it is, beside a translated
  status.
- Swedish words are those of [`docs/swedish-terms.md`](../swedish-terms.md).

## For the developer to decide

The numbers are those of the pull request's questions.

| No. | Question | Proposed |
|---|---|---|
| 1 | Is a mail written in the language in force? (§7) | Yes |
| 2 | `Ctx::language()` and typed Rust texts, and no translation function? (§7) | Yes |
| 3 | Does the weekend post follow the language in force? (§7) | Yes. A Swedish deployment then has to have `sv` set before that is built |
| 4 | General page or Theme page for the choice? (§1) | General |
| 5 | A command for the language too? (§1) | Yes |

The terms that are open are listed in `docs/swedish-terms.md`.

## Consequences

- Positive: a Swedish organization gets a Swedish panel without a developer changing code.
- Positive: a misspelt or forgotten text fails the build, not in front of a user.
- Positive: no new dependency.
- Negative: a translator edits a TypeScript or a Rust file.
- Negative: all languages are sent to every browser, for now.
- Negative: until every page is moved, a Swedish panel is partly in English.
- Negative: after a change of language, the panel config's texts need a new build to match.
- Negative: with Proposal 2 the contract grows by a type and a method, and a module with mail keeps
  texts in two places.
- Negative: with Proposal 3 a deployment with no language set gets the weekend post in English once
  that is built.

## Alternatives considered

- **Fluent files** (ADR 0005 §12). Its text names are plain strings, which the build would not check
  without extra tooling, and its React package has had no release since August 2023.
- **Reading the language at each use** instead of loading the app afterwards. A text kept in a
  constant outside a page, as the refusal texts are, would stay English with no error.
- **A translation function in the context**, for the server's texts. It needs a text format, names
  that nothing checks, and more in the contract, for a handful of texts.
- **A language per user.** Not now. Nothing here prevents it: the page learns its language in one
  place, and the server picks tile titles for each answer.

## Edits made in other documents

- ADR 0005: header line; notes in §2, §3, §4, §7, §12 and §13.
- ADR 0006: header line; note in §4.
- ADR 0012: header line.
- ADR 0014: header line; note in §3.
- ADR 0017: header line; notes in §1 and §4.
