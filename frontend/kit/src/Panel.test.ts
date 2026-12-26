import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Panel } from "./Panel";

describe("Panel", () => {
  // Free text, such as a name someone wrote, may be one long word
  it("breaks a word that is wider than the panel, in whatever stands in it", () => {
    const panel = renderToStaticMarkup(h(Panel, { children: "x" }));
    expect(panel).toMatch(/^<div class="[^"]*\bwrap-anywhere\b/);
  });
});
