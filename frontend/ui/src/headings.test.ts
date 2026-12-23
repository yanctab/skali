import { Summary } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { MenuBar } from "./MenuBar";

const sources = import.meta.glob<string>(["./**/*.tsx", "../../../tiles/*/frontend/src/**/*.tsx"], {
  query: "?raw",
  import: "default",
  eager: true,
});

// Which hovers reach a finger is checked in `hover.test.ts`
describe("what can be clicked answers the pointer", () => {
  it("the logo and name in the menu bar", () => {
    const bar = h(MenuBar, { name: "Example Club", entries: [], actions: [] });
    const markup = renderToStaticMarkup(h(MemoryRouter, null, bar));
    expect(/<a class="([^"]*)"[^>]*href="\/"/.exec(markup)![1]).toMatch(/(^| )hover:bg-/);
  });

  it("a heading that opens a section", () => {
    const markup = renderToStaticMarkup(h(Summary, null, "Members"));
    expect(markup).toMatch(/^<summary class="[^"]* hover:bg-[^"]*">Members<\/summary>$/);
  });

  it("every such heading is the kit's", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(20);
    for (const [path, source] of Object.entries(sources)) {
      expect(source, path).not.toContain("<summary");
    }
  });
});
