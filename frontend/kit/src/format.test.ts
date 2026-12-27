import { afterEach, describe, expect, it } from "vitest";
import { compareNames, dateFormat, formatNumber } from "./format";
import { setLanguage } from "./language";

afterEach(() => setLanguage("en"));

const time = new Date("2027-08-16T12:00:00Z");
const long = { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" } as const;

describe("dates, numbers and names in the chosen language", () => {
  it("writes a date in Swedish, and in English the British way", () => {
    const date = dateFormat(long);
    const written = ["sv", "en"].map((code) => {
      setLanguage(code);
      return date.format(time);
    });
    expect(written).toEqual(["16 augusti 2027", "16 August 2027"]);
  });

  it("writes a number with a decimal comma in Swedish", () => {
    setLanguage("sv");
    expect(formatNumber(12345.5)).toBe("12\u00a0345,5");
  });

  it("sorts Å, Ä and Ö last in Swedish, and team 2 before team 10", () => {
    setLanguage("sv");
    const names = ["Öberg", "Zander", "Äng", "Team 10", "Ågren", "Team 2"];
    expect(names.sort(compareNames)).toEqual([
      "Team 2",
      "Team 10",
      "Zander",
      "Ågren",
      "Äng",
      "Öberg",
    ]);
  });
});
