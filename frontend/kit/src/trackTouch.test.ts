import { describe, expect, it } from "vitest";
import { trackTouch } from "./trackTouch";

function page() {
  const marks = new Set<string>();
  const root = Object.assign(new EventTarget(), {
    toggleAttribute: (name: string, on: boolean) => (on ? marks.add(name) : marks.delete(name)),
  });
  trackTouch(root as unknown as HTMLElement);
  const point = (type: string, pointerType: string) =>
    root.dispatchEvent(Object.assign(new Event(type), { pointerType }));
  return { marks, point };
}

describe("trackTouch", () => {
  it("marks the page while the pointer is a finger, until a mouse comes", () => {
    for (const type of ["pointerover", "pointerdown", "pointermove"]) {
      const { marks, point } = page();
      point(type, "touch");
      expect(marks, type).toContain("data-touch");
      point(type, "mouse");
      expect(marks, type).not.toContain("data-touch");
    }
  });
});
