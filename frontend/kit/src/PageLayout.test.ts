import { describe, expect, it } from "vitest";
import { PageLayout } from "./PageLayout";

describe("PageLayout", () => {
  it("puts the hero glow on the band, not on the content", () => {
    const [band, content] = PageLayout({ title: "Users", children: null }).props.children;
    expect(band.props.className.split(" ")).toContain("hero-glow");
    expect(content.props.className).not.toContain("hero-glow");
  });
});
