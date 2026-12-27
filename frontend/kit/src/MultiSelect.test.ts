import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MultiSelect } from "./index";
import { matching } from "./MultiSelect";

const options = ["Alpha", "Bravo", "Charlie", "Delta"];

/** What the closed control's button shows, as one run of words. */
function shown(picked: string[], offered = options): string {
  const html = renderToStaticMarkup(
    h(MultiSelect, { label: "Fruit", empty: "Any", options: offered, picked, onPick() {} }),
  );
  const button = /<button\b[^>]*>(.*?)<\/button>/.exec(html)![1];
  return button
    .replace(/<[^>]+>/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

describe("MultiSelect, closed", () => {
  it("says the given words with nothing picked, the names when few, else the first and how many more", () => {
    expect([
      shown([]),
      shown(["Bravo"]),
      shown(["Charlie", "Bravo"]),
      shown(["Delta", "Charlie", "Bravo"]),
    ]).toEqual(["Any", "Bravo", "Bravo, Charlie", "Bravo and 2 more"]);
  });
});

describe("MultiSelect, narrowed", () => {
  it("keeps what has the typed text in it, ignoring case, and all of it for none", () => {
    expect([
      matching(options, "AL"),
      matching(options, " r "),
      matching(options, "zz"),
      matching(options, ""),
    ]).toEqual([["Alpha"], ["Bravo", "Charlie"], [], options]);
  });
});
