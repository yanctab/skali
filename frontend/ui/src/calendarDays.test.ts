import { setLanguage } from "@skali/kit/language";
import { afterEach, expect, it } from "vitest";
import { period } from "../../../tiles/calendar/frontend/src/view";

afterEach(() => setLanguage("en"));

it("begins a day or a month as a heading with a capital in both languages", () => {
  const titles = ["sv", "en"].flatMap((code) => {
    setLanguage(code);
    return [period("day", "2098-09-01").title, period("month", "2098-09-01").title];
  });
  expect(titles).toEqual([
    "Måndag 1 september 2098",
    "September 2098",
    "Monday 1 September 2098",
    "September 2098",
  ]);
});
