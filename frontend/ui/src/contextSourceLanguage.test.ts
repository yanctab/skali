import { ApiError, createClient } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { AdminPage } from "../../../tiles/context/frontend/src/AdminPage";
import {
  CrawlStatus,
  History,
  Latest,
  refusal as crawlRefusal,
} from "../../../tiles/context/frontend/src/CrawlStatus";
import {
  DeleteSource,
  question,
  refusal as deleteRefusal,
} from "../../../tiles/context/frontend/src/DeleteSource";
import { refusal, SourceForm, type Source } from "../../../tiles/context/frontend/src/SourceForm";
import { contextTexts } from "../../../tiles/context/frontend/src/texts";

/** What people have written, and names, which no language changes. */
const written = [
  "Senior squad",
  "https://club.example",
  "/lag/senior",
  "Cut here",
  "Remove me",
  "Ann Admin",
  "the site answered 500",
  "every page failed",
];

/** Names that are the same in every language. */
const same = ["Svenskalag", "User-Agent"];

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

it("has the heading and the tabs of Context settings in the chosen language", () => {
  const props = { client, moduleId: "context", tileId: "context", params: {} };
  const around = () => {
    const markup = renderToStaticMarkup(h(AdminPage, props));
    const found = [
      ...markup.matchAll(
        /<h1[^>]*>([^<]+)<|role="tab"[^>]*>([^<]+)<|role="tablist" aria-label="([^"]+)"/g,
      ),
    ];
    return found.map((match) => (match[1] ?? match[2] ?? match[3])!);
  };
  setLanguage("en");
  expect(around()).toEqual(expect.arrayContaining(["Context settings", "Pages", "Documents"]));
  expect(english(around)).toEqual([]);
});

const source: Source = {
  start_url: "https://club.example",
  other_urls: [],
  sections: [
    { name: "Senior squad", description: "", patterns: ["/lag/senior"], interval: "7d" },
    { name: "", description: "", patterns: [], interval: "once" },
  ],
  excludes: [],
  pause_ms: 1000,
  max_pages: 100,
  user_agent: "",
  content_ids: [],
  cut_at: ["Cut here"],
  remove: ["Remove me"],
};

it("has the source's form in the chosen language, what is written as written", () => {
  const form = () => renderToStaticMarkup(h(SourceForm, { source, save: async () => source }));
  expect(english(() => words(form()))).toEqual([]);
  setLanguage("sv");
  expect(form()).toContain(">Senior squad<");
  setLanguage("en");
});

it("says why a source was not saved in the chosen language", () => {
  const reasons = [
    "start_url_invalid",
    "other_url_invalid",
    "pattern_invalid",
    "interval_unknown",
    "section_name_empty",
    "section_name_twice",
    "section_name_of_documents",
    null,
  ];
  expect(english(() => reasons.map((reason) => refusal(new ApiError(400, reason))))).toEqual([]);
});

const run = {
  id: 1,
  started: "2026-03-02T12:00:00Z",
  ended: "2026-03-02T12:01:00Z" as string | null,
  started_by: null as number | null,
  started_by_name: "Ann Admin",
  status: "done_with_errors" as const,
  new: 1,
  changed: 2,
  unchanged: 1,
  removed: 0,
  errors: Array<string>(21).fill("/lag/senior: the site answered 500"),
};
const going = { ...run, id: 2, status: "running" as const, ended: null, errors: [] };
const progress = { fetched: 3, queue_left: 4, current_page: "/lag/senior" };
const runs = [
  run,
  { ...going, progress },
  { ...going, id: 3, progress: { ...progress, current_page: null } },
  { ...run, id: 4, status: "failed" as const, new: 0, changed: 0, errors: ["every page failed"] },
  { ...run, id: 5, status: "interrupted" as const, ended: null, started_by: 7 },
  { ...run, id: 6, status: "done" as const, errors: [] },
];

it("has the crawl and its runs in the chosen language, what the server says as it says it", () => {
  const shown = () => [
    renderToStaticMarkup(h(CrawlStatus, { client, moduleId: "context" })),
    ...runs.map((of) => renderToStaticMarkup(h(Latest, { run: of, now: "2026-03-02T12:02:05Z" }))),
    renderToStaticMarkup(h(History, { runs })),
  ];
  expect(english(() => words(shown().join("")))).toEqual([]);
});

it("says why a crawl was not started in the chosen language", () => {
  const reasons = ["crawl_running", "no_source", null];
  const said = () => reasons.map((reason) => crawlRefusal(new ApiError(409, reason)));
  expect(english(said)).toEqual([]);
});

it("counts errors with the chosen language's plural", () => {
  setLanguage("sv");
  const counted = [1, 2].map((count) => {
    const of = { ...run, errors: Array<string>(count).fill("every page failed") };
    return /<summary[^>]*>([^<]*\d[^<]*)</.exec(
      renderToStaticMarkup(h(Latest, { run: of, now: "" })),
    )?.[1];
  });
  expect(counted).toEqual([contextTexts.errorCount(1), contextTexts.errorCount(2)]);
  setLanguage("en");
});

it("has the deletion of the source in the chosen language", () => {
  const button = () =>
    renderToStaticMarkup(
      h(DeleteSource, { countPages: async () => 0, remove: async () => {}, onGone: () => {} }),
    );
  const errors = [new ApiError(403, "forbidden"), new ApiError(409, "crawl_running"), new Error()];
  const shown = () => [
    ...words(button()),
    ...[0, 1, 2].map(question),
    ...errors.map(deleteRefusal),
  ];
  expect(english(shown)).toEqual([]);
});

it("asks about one page and about several with the chosen language's plural", () => {
  setLanguage("sv");
  const counted = [question(1), question(2)].map((text) => text.match(/\d \p{L}+/u)?.[0]);
  expect(new Set(counted.map((said) => said?.slice(2))).size).toBe(2);
  setLanguage("en");
});
