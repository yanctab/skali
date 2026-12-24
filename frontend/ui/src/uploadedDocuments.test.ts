import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Facts } from "../../../tiles/context/frontend/src/Reader";
import { Hits } from "../../../tiles/context/frontend/src/SearchPage";

const crawled = {
  id: 1,
  title: "Fees",
  section: "Fixed pages",
  url: "https://club.example/sida/1",
  fetched: "2026-03-02T12:00:00Z",
  changed: "2026-03-01T12:00:00Z",
  uploaded: false,
  status: "stale" as const,
};
const upload = { ...crawled, section: "Documents", uploaded: true, status: "current" as const };

/** What a hit on the search page shows. */
function hit(page: typeof crawled | typeof upload, last: number | null = null): string {
  const stale = !page.uploaded;
  const matched = { ...page, heading_path: [], extract: "x", stale };
  return renderToStaticMarkup(h(Hits, { hits: [matched], last, open: () => {} }));
}

/** What the reader says beside the text. */
const facts = (page: typeof crawled | typeof upload) => renderToStaticMarkup(h(Facts, { page }));

/** The words a page's markup marks a date or a fact with. */
const says = (markup: string) =>
  ["Fetched", "Uploaded", "Source", "Status", "Stale", "href="].filter((word) =>
    markup.includes(word),
  );

describe("an uploaded document", () => {
  it("is a hit with its upload date, its address and no freshness mark", () => {
    expect(says(hit(upload))).toEqual(["Uploaded", "href="]);
  });

  it("without an address is a hit with no link", () => {
    expect(says(hit({ ...upload, url: "" }))).toEqual(["Uploaded"]);
  });

  it("is read with its upload date, its address and no freshness mark", () => {
    expect(says(facts(upload))).toEqual(["Uploaded", "Source", "href="]);
  });

  it("without an address is read with no source", () => {
    expect(says(facts({ ...upload, url: "" }))).toEqual(["Uploaded"]);
  });
});

describe("a crawled page", () => {
  it("is a hit with its address, when it was fetched and that it is stale", () => {
    expect(says(hit(crawled))).toEqual(["Fetched", "Stale", "href="]);
  });

  it("is the hit to come back to when it was the last one opened, by its id", () => {
    expect(hit(crawled, crawled.id)).toContain("autofocus");
  });

  it("is read with its source, when it was fetched and its status", () => {
    expect(says(facts(crawled))).toEqual(["Fetched", "Source", "Status", "Stale", "href="]);
  });
});
