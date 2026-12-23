import { describe, expect, it } from "vitest";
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
});
