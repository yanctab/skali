import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Badge } from "./Badge";
import { Card } from "./Card";

const classes = () => Card({ title: "Hello" }).props.className.split(" ") as string[];

describe("Card", () => {
  it("lifts by the shared motion tokens, only where motion is welcome and on a hover", () => {
    const moving = classes().filter((name) => name.includes("translate-y"));
    expect(moving).toEqual([
      expect.stringMatching(/^motion-safe:link-hover:-translate-y-\(--motion-lift\)$/),
    ]);
    expect(classes()).toContain("duration-(--motion-duration)");
  });

  it("answers a hover only through the kit's guarded variant", () => {
    const hovered = classes().filter((name) => name.includes("hover:"));
    expect(hovered).not.toEqual([]);
    for (const name of hovered) expect(name).toMatch(/(^|:)link-hover:/);
  });

  it("draws its badge in the look for dark surfaces", () => {
    const badge = renderToStaticMarkup(h(Badge, { on: "dark", children: "Public" }));
    expect(renderToStaticMarkup(h(Card, { title: "Hello", badge: "Public" }))).toContain(badge);
  });

  it("is glass with depth when it can be opened", () => {
    expect(classes()).toEqual(expect.arrayContaining(["glass", "shadow-tile"]));
  });

  it.each(["disabled", "switchedOff"])("lies flat when %s: depth says what can be used", (off) => {
    const flat = Card({ title: "Hello", [off]: true }).props.className as string;
    expect(flat).not.toMatch(/(^|[ :])(glass|shadow-)/);
  });

  it("draws its badge in the tone it is given, such as for something that needs doing", () => {
    const badge = renderToStaticMarkup(h(Badge, { on: "dark", tone: "accent", children: "Held" }));
    const card = h(Card, { title: "Hello", badge: "Held", badgeTone: "accent" });
    expect(renderToStaticMarkup(card)).toContain(badge);
  });
});
