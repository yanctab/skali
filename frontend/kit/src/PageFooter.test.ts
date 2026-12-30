import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterAll, describe, expect, it } from "vitest";
import { PageFooter } from "./index";
import { setLanguage } from "./language";

const draw = (name: string | null) =>
  renderToStaticMarkup(h(PageFooter, { logo: "/crest.svg", name }));
const words = (html: string) => html.replace(/<[^>]*>/g, "");

afterAll(() => setLanguage("en"));

describe("the footer", () => {
  it("shows the club's logo, named, and then who made the panel", () => {
    const html = draw("Example Club");
    expect(html).toMatch(/<footer .*<img src="\/crest\.svg" alt="Example Club".*by/);
    expect(words(html)).toBe("by skáli");
  });

  it("leaves the logo unnamed while the name is not known", () => {
    expect(draw(null)).toContain('alt=""');
  });

  it("says the same in Swedish, marked as English, and leads nowhere", () => {
    setLanguage("sv");
    const html = draw("Example Club");
    expect(words(html)).toBe("by skáli");
    expect(html).toContain('lang="en"');
    expect(html).not.toContain("<a");
  });
});
