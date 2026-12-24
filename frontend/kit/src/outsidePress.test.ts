import { describe, expect, it } from "vitest";
import { onOutsidePress } from "./outsidePress";

describe("onOutsidePress", () => {
  it("answers a press outside the element, not one inside, until removed", () => {
    const page = new EventTarget();
    const inside = new EventTarget();
    const element = { ownerDocument: page, contains: (node: unknown) => node === inside };
    let presses = 0;
    const remove = onOutsidePress(element as unknown as HTMLElement, () => presses++);
    const press = (target: EventTarget) => {
      const event = new Event("pointerdown");
      Object.defineProperty(event, "target", { value: target });
      page.dispatchEvent(event);
      return presses;
    };

    expect([press(inside), press(new EventTarget())]).toEqual([0, 1]);
    remove();
    expect(press(new EventTarget())).toBe(1);
  });
});
