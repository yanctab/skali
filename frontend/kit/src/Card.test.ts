import { describe, expect, it } from "vitest";
import { Card } from "./Card";

const classes = () => Card({ title: "Hello" }).props.className.split(" ") as string[];

describe("Card", () => {
  it("lifts by the shared motion tokens, only where motion is welcome and there is a hover", () => {
    const moving = classes().filter((name) => name.includes("translate-y"));
    expect(moving).toEqual([
      expect.stringMatching(
        /^motion-safe:\[@media\(hover:hover\)\]:.*-translate-y-\(--motion-lift\)$/,
      ),
    ]);
    expect(classes()).toContain("duration-(--motion-duration)");
  });

  it("is not left lifted by a tap, also where the device says it can hover", () => {
    for (const name of classes()) {
      if (name.includes(":hover")) expect(name).toContain(":not-data-touch:");
    }
    const marks: boolean[] = [];
    const currentTarget = { toggleAttribute: (_: string, on: boolean) => marks.push(on) };
    const { onPointerEnter } = Card({ title: "Hello" }).props;
    onPointerEnter({ pointerType: "touch", currentTarget });
    onPointerEnter({ pointerType: "mouse", currentTarget });
    expect(marks).toEqual([true, false]);
  });
});
