import { expect, it } from "vitest";
import { closeOnEscape } from "../../../tiles/calendar/frontend/src/EventForm";

/** Which of `keys`, pressed in the form, close it and are thereby used up. */
function pressed(...keys: { key: string; defaultPrevented?: boolean }[]) {
  return keys.map(({ key, defaultPrevented = false }) => {
    let closed = false;
    let used = false;
    closeOnEscape({ key, defaultPrevented, preventDefault: () => (used = true) }, () => {
      closed = true;
    });
    return [closed, used];
  });
}

it("closes the event form at Escape, which then closes nothing else", () => {
  expect(
    pressed({ key: "Escape" }, { key: "Enter" }, { key: "Escape", defaultPrevented: true }),
  ).toEqual([
    [true, true],
    [false, false],
    [false, false],
  ]);
});
