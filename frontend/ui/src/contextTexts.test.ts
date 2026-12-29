import { createClient } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { PageList } from "../../../tiles/context/frontend/src/PagesTab";
import { Facts, Reader } from "../../../tiles/context/frontend/src/Reader";
import { Hits, SearchPage, summary } from "../../../tiles/context/frontend/src/SearchPage";
import { contextTexts } from "../../../tiles/context/frontend/src/texts";

afterEach(() => setLanguage("en"));

it("says the number of pages found with the chosen language's plural", () => {
  setLanguage("sv");
  const said = (count: number) => summary({ query: "avgift", hits: Array(count).fill(null) });
  expect([said(1), said(2)]).toEqual([contextTexts.results(1), contextTexts.results(2)]);
});

// The static pages ask the server for nothing
const client = createClient(async () => new Response());
const nothing = () => undefined;

const page = {
  id: 1,
  title: "Fees & dues",
  section: "Fixed pages",
  url: "https://club.example/sida/1",
  fetched: "2026-03-02T12:00:00Z",
  changed: "2026-03-01T12:00:00Z",
  uploaded: false,
  status: "stale" as const,
};
const bare = { ...page, id: 2, title: "", section: "", url: "", status: "current" as const };

it("has the pages and the search in the chosen language, what is written as written", () => {
  setLanguage("sv");
  const hit = { ...page, heading_path: ["Membership"], extract: "Paid in May.", stale: true };
  const hits = [hit, { ...hit, id: 2, title: "", uploaded: true, stale: false }];
  const props = { client, moduleId: "context", tileId: "context-search", params: {} };
  const html = [
    h(SearchPage, props),
    h(Hits, { hits, last: null, open: nothing }),
    h(PageList, { pages: [page, bare], last: null, open: nothing }),
    h(Facts, { page }),
    h(Facts, { page: { ...bare, uploaded: true } }),
    h(Reader, {
      client,
      moduleId: "context",
      path: "/pages/1",
      back: contextTexts.allPages,
      close: nothing,
    }),
  ]
    .map((element) => renderToStaticMarkup(element))
    .join("");

  // The form, the reader's text and the messages come only after an answer from the server
  const shown = [
    contextTexts.upToDate,
    contextTexts.stale,
    contextTexts.source,
    contextTexts.section,
    contextTexts.noSection,
    contextTexts.documentUploaded,
    contextTexts.fetched,
    contextTexts.changed,
    contextTexts.status,
    contextTexts.untitled,
    contextTexts.open,
    contextTexts.openPage("Fees &amp; dues"),
    contextTexts.allPages,
    contextTexts.searchTitle,
    contextTexts.searchLead,
    contextTexts.under("Membership"),
  ];
  expect(shown.filter((text) => !html.includes(text))).toEqual([]);
  expect(html).toContain(">Fees &amp; dues<");
  expect(html).toContain(">Fixed pages<");
  expect(html).toContain("Paid in May.");
});
