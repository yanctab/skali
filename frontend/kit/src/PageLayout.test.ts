import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { PageLayout } from "./PageLayout";

describe("PageLayout", () => {
  it("puts the hero glow on the band, not on the content", () => {
    const [band, content] = PageLayout({ title: "Users", children: null }).props.children;
    expect(band.props.className.split(" ")).toContain("hero-glow");
    expect(content.props.className).not.toContain("hero-glow");
  });

  it("draws the lead and the foot on the band, not on the content", () => {
    const page = { title: "Users", lead: "Who can log in.", foot: "Two views", children: "List" };
    const [band, content] = PageLayout(page).props.children;
    const words = (part: typeof band) => renderToStaticMarkup(h("div", part.props));
    expect([words(band), words(content)]).toEqual([
      expect.stringMatching(/Who can log in\..*Two views/),
      expect.not.stringMatching(/Who can log in|Two views/),
    ]);
  });

  it("puts the tab row at the band's foot and the views in the content", () => {
    const tabs = [{ id: "teams", label: "Teams", content: "The teams" }];
    const page = { title: "Settings", tabs: { label: "Settings", tabs }, children: "Notice" };
    const markup = renderToStaticMarkup(h(PageLayout, page));
    const [band, content] = markup.split("data-page-body");
    expect([band, content]).toEqual([
      expect.stringContaining('role="tablist"'),
      expect.stringMatching(/Notice.*role="tabpanel"[^>]*>The teams/),
    ]);
    expect(content).not.toContain('role="tablist"');
  });
});
