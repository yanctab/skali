import { ApiError } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { DocumentForm, refusal } from "../../../tiles/context/frontend/src/DocumentForm";
import { Facts } from "../../../tiles/context/frontend/src/Reader";
import { SameName } from "../../../tiles/context/frontend/src/SameName";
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

/** The form as it shows a converted file that is not added yet. */
const preview = (fileName: string, replaces?: string) =>
  renderToStaticMarkup(
    h(DocumentForm, {
      heading: `Preview of ${fileName}`,
      previewOf: fileName,
      replaces,
      draft: { title: "Rules", section: "Documents", url: "", markdown: "x" },
      sections: [],
      action: "Add to library",
      failed: "x",
      save: async () => {},
      cancel: () => {},
    }),
  );

describe("the preview", () => {
  it("of a PDF says that headings and tables are mostly lost", () => {
    expect(preview("Rules.PDF")).toContain("headings and tables are mostly lost");
  });

  it("of a Word file says nothing of the kind", () => {
    expect(preview("rules.docx")).not.toContain("mostly lost");
  });

  it("of a new edition says that hand edits to the old text are lost", () => {
    expect(preview("rules.docx", "Fees")).toContain("by hand to the old text are lost");
  });

  it("of a new document says nothing of hand edits", () => {
    expect(preview("rules.docx")).not.toContain("by hand");
  });
});

describe("a refused PDF", () => {
  it("that is scanned is said to have no text", () => {
    const error = new ApiError(400, "file_scanned");
    expect(refusal(error, "x")).toContain("no text");
  });
});

describe("a file with the name of a document's file", () => {
  const changed = "2026-03-01T12:00:00Z";
  const file_name = "rules.docx";
  const question = renderToStaticMarkup(
    h(SameName, {
      fileName: file_name,
      documents: [
        { id: 1, title: "Youth rules", section: "Documents", file_name, changed },
        { id: 2, title: "Senior rules", section: "Policies", file_name, changed },
      ],
      replace: () => {},
      add: () => {},
      cancel: () => {},
    }),
  );

  it("is offered to replace each of those documents, by name", () => {
    expect(question).toContain('aria-label="Replace Youth rules in Documents"');
    expect(question).toContain('aria-label="Replace Senior rules in Policies"');
  });

  it("is offered to be added as a new document", () => {
    expect(question).toContain("Add as a new document");
  });
});
