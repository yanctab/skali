import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { History, Latest } from "../../../tiles/context/frontend/src/CrawlStatus";

const errors = Array.from({ length: 64 }, (_, at) => `/sida/${at + 1}: the site answered 500`);

const run = {
  id: 1,
  started: "2026-03-02T12:00:00Z",
  ended: "2026-03-02T12:01:00Z",
  started_by: null,
  status: "done_with_errors" as const,
  new: 1,
  changed: 0,
  unchanged: 0,
  removed: 0,
  errors,
};
const failed = {
  ...run,
  status: "failed" as const,
  new: 0,
  errors: [...errors, "every page failed"],
};

const card = (of: typeof run | typeof failed) =>
  renderToStaticMarkup(h(Latest, { run: of, now: run.ended }));
const history = (of: typeof run | typeof failed) =>
  renderToStaticMarkup(h(History, { runs: [of] }));

/** The fold that holds the errors: its heading and what it opens to. */
const fold = (markup: string) =>
  /<details><summary[^>]*>(\d+ errors)<\/summary>(.*?)<\/details>/.exec(markup);

describe.each([
  ["the Crawl card", card],
  ["Run history", history],
])("the errors in %s", (_, shown) => {
  it("are folded under their count, the first 20 listed and the rest counted", () => {
    const [, heading, body = ""] = fold(shown(run)) ?? [];
    expect([heading, body.match(/<li>/g)?.length, body.includes("and 44 more")]).toEqual([
      "64 errors",
      20,
      true,
    ]);
  });

  it("of a run where every page failed stand apart from that reason", () => {
    const markup = shown(failed);
    expect([fold(markup)?.[1], markup.includes(">every page failed<")]).toEqual([
      "64 errors",
      true,
    ]);
  });
});

describe("a run where every page failed", () => {
  it("is shown as failed, in the danger colour", () => {
    expect(card(failed)).toMatch(/class="[^"]*danger[^"]*"[^>]*>Failed</);
  });
});
