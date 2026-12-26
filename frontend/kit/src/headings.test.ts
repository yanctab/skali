import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Eyebrow } from "./Eyebrow";
import { IconChip } from "./IconChip";
import { Panel } from "./Panel";
import { SectionTitle } from "./SectionTitle";

describe("the heading of a part of a page", () => {
  it("draws its icon in a chip of its tone before the words", () => {
    const icon = h("svg");
    const chip = renderToStaticMarkup(h(IconChip, { tone: "secondary", children: icon }));
    const title = h(SectionTitle, { icon, tone: "secondary", children: "Members" });
    const markup = renderToStaticMarkup(title);
    expect([markup.includes(`${chip}<h2`), markup.includes(">Members</h2>")]).toEqual([true, true]);
  });
});

describe("the tells of a generated page", () => {
  it("are not in the eyebrow, which is in sentence case", () => {
    const markup = renderToStaticMarkup(h(Eyebrow, { children: "Members" }));
    expect(markup).not.toMatch(/uppercase|tracking-/);
  });

  it("are not in the panel, which has the radius and elevation of its level", () => {
    const markup = renderToStaticMarkup(h(Panel, { children: "x" }));
    expect(markup.match(/(?<![\w:-])(rounded|shadow)-[\w/-]+/g)).toEqual([
      "rounded-panel",
      "shadow-panel",
    ]);
  });
});
