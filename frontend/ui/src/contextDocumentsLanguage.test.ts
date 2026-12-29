import { ApiError, createClient } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { DeleteDocument } from "../../../tiles/context/frontend/src/DeleteDocument";
import { DocumentForm, refusal } from "../../../tiles/context/frontend/src/DocumentForm";
import {
  DocumentList,
  DocumentsTab,
  startingSection,
} from "../../../tiles/context/frontend/src/DocumentsTab";
import { Facts } from "../../../tiles/context/frontend/src/Reader";
import { SameName } from "../../../tiles/context/frontend/src/SameName";
import { Hits } from "../../../tiles/context/frontend/src/SearchPage";
import { contextTexts } from "../../../tiles/context/frontend/src/texts";

/** What people have written, and names, which no language changes. */
const written = ["Youth rules", "Policies", "youth.pdf", "Pay in May."];

/** Names and words that are the same in both languages. */
const same = ["Markdown", "LLM", "Text"];

/** What a person reads or hears in the markup: its texts and the texts in its attributes. */
const words = (markup: string) =>
  [...markup.matchAll(/>([^<]+)<| (?:alt|aria-label|placeholder|title)="([^"]+)"/g)].map((found) =>
    (found[1] ?? found[2])!.trim(),
  );

/** Whether something is left of a text without the names. */
const translatable = (text: string) =>
  /\p{L}/u.test([...written, ...same].reduce((rest, word) => rest.replaceAll(word, ""), text));

/** What is said in Swedish as it was in English. */
function english(shown: () => string[]): string[] {
  const said = (language: string) => {
    setLanguage(language);
    return shown();
  };
  try {
    const inEnglish = said("en");
    return said("sv").filter((text) => inEnglish.includes(text) && translatable(text));
  } finally {
    setLanguage("en");
  }
}

// The static pages ask the server for nothing
const client = createClient(async () => new Response());
const nothing = () => undefined;
const save = async () => {};

const document = {
  id: 1,
  title: "Youth rules",
  section: "Policies",
  file_name: "youth.pdf",
  changed: "2026-03-01T12:00:00Z",
};

/** The tab, a row of its list, the preview, the question on a name and the delete button. */
const views = () => [
  h(DocumentsTab, { client, moduleId: "context" }),
  h(DocumentList, { documents: [document], last: null, open: nothing }),
  h(DocumentForm, {
    heading: document.title,
    previewOf: document.file_name,
    replaces: document.title,
    draft: { title: document.title, section: "Policies", url: "", markdown: "Pay in May." },
    sections: [],
    action: document.title,
    failed: "",
    save,
    cancel: nothing,
  }),
  h(SameName, {
    fileName: document.file_name,
    documents: [document],
    replace: nothing,
    add: nothing,
    cancel: nothing,
  }),
  h(DeleteDocument, { title: document.title, remove: save, onGone: nothing }),
];

/** Why the server refuses a file or a document. */
const reasons = [
  "file_type_unknown",
  "file_too_large",
  "file_not_utf8",
  "file_unreadable",
  "file_scanned",
  "text_too_large",
  "converter_missing",
  "converter_busy",
  "conversion_too_slow",
  "conversion_out_of_memory",
  "title_missing",
  "section_missing",
  "url_invalid",
  "section_name_taken",
  "no_document",
];

it("has the Documents tab in the chosen language, what is written as written", () => {
  const shown = () => [
    ...views().flatMap((view) => words(renderToStaticMarkup(view))),
    ...reasons.map((reason) => refusal(new ApiError(400, reason), "")),
  ];
  expect(english(shown)).toEqual([]);

  setLanguage("sv");
  const html = views()
    .map((view) => renderToStaticMarkup(view))
    .join("");
  setLanguage("en");
  expect(written.filter((text) => !html.includes(text))).toEqual([]);
});

it("says of an uploaded document that it was uploaded with a text of a document's own", () => {
  setLanguage("sv");
  const upload = {
    ...document,
    url: "",
    fetched: document.changed,
    uploaded: true,
    status: "current" as const,
  };
  const hit = { ...upload, heading_path: [], extract: "Pay in May.", stale: false };
  const facts = renderToStaticMarkup(h(Facts, { page: upload }));
  const found = renderToStaticMarkup(h(Hits, { hits: [hit], last: null, open: nothing }));
  const expected = [contextTexts.documentUploaded, contextTexts.documentUploadedAt("")];
  setLanguage("en");

  expect(facts).toContain(expected[0]);
  expect(found).toContain(expected[1]);
});

it("says of a document's row when it changed with a text of a document's own", () => {
  setLanguage("sv");
  const upload = {
    ...document,
    url: "",
    fetched: document.changed,
    uploaded: true,
    status: "current" as const,
  };
  const hit = { ...upload, heading_path: [], extract: "Pay in May.", stale: false };
  const rows = [
    h(DocumentList, { documents: [document], last: null, open: nothing }),
    h(SameName, {
      fileName: "youth.pdf",
      documents: [document],
      ...{ replace: nothing, add: nothing, cancel: nothing },
    }),
    h(Hits, { hits: [hit], last: null, open: nothing }),
  ].map((view) => renderToStaticMarkup(view));
  const fetched = renderToStaticMarkup(
    h(Hits, { hits: [{ ...hit, uploaded: false }], last: null, open: nothing }),
  );
  const expected = { document: contextTexts.documentChanged, page: contextTexts.changed };
  setLanguage("en");

  expect(expected.document).not.toEqual(expected.page);
  for (const row of rows) expect(row).toContain(`>${expected.document}<`);
  expect(fetched).toContain(`>${expected.page}<`);
});

it("starts a new document in the section Documents in every language", async () => {
  const none = createClient(async () => Response.json({ source: null }));
  const taken = createClient(async () =>
    Response.json({ source: { sections: [{ name: "Documents" }] } }),
  );
  setLanguage("sv");
  try {
    expect(await startingSection(none, "context")).toBe("Documents");
    expect(await startingSection(taken, "context")).toBe("");
  } finally {
    setLanguage("en");
  }
});

it("says of a document's reader when it changed with a text of a document's own", () => {
  setLanguage("sv");
  const upload = {
    ...document,
    url: "",
    fetched: document.changed,
    uploaded: true,
    path: "/dokument/1",
    status: "current" as const,
  };
  const facts = renderToStaticMarkup(h(Facts, { page: upload }));
  const expected = contextTexts.documentChanged;
  setLanguage("en");

  expect(facts).toContain(`>${expected}<`);
});
