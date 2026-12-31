import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import { UnsavedQuestion } from "../../../tiles/calendar/frontend/src/EventDetails";
import { unsaved } from "../../../tiles/calendar/frontend/src/eventFields";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";

// What a narrow week and day are to get right

const match: CalendarEvent = {
  id: 1,
  origin: "svenskalag",
  kind: "match",
  status: "scheduled",
  team: "Flickor Vit",
  home: "Innebandyklubben",
  away: "Gymnastikföreningen",
  series: null,
  title: "Derby",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:30:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "North Hall",
};

afterEach(() => setLanguage("en"));

/** The grid of a week or a day, without the list that takes a narrow week's place. */
function grid(view: "week" | "day" | "month", events: CalendarEvent[]): string {
  const html = renderToStaticMarkup(
    h(CalendarViews, {
      view,
      date: "2098-09-01",
      events,
      onOpen() {},
      onView() {},
      onDate() {},
    }),
  );
  return html.split('<div class="@2xl:hidden">')[0]!;
}

/** The texts that are marked as Swedish. */
const swedish = (html: string) =>
  [...html.matchAll(/<span lang="sv">([^<]*)<\/span>/g)].map(([, text]) => text);

describe.each(["en", "sv"])("club and team names, in %s", (language) => {
  it.each(["week", "day"] as const)("are marked as Swedish in a %s", (view) => {
    setLanguage(language);
    expect(swedish(grid(view, [match]))).toEqual(
      expect.arrayContaining(["Innebandyklubben", "Gymnastikföreningen", "Flickor Vit"]),
    );
  });
});

describe.each(["en", "sv"])("hyphens in an event, in %s", (language) => {
  it.each(["week", "day"] as const)("are under 56rem of the grid only, in a %s", (view) => {
    setLanguage(language);
    const classes = grid(view, [match]).match(/class="[^"]*hyphens-[^"]*"/)![0];
    // With no width before it a class holds for every grid; `@4xl` is from 56rem
    expect(classes.match(/[^" ]*hyphens-\w+/g)).toEqual(["hyphens-auto", "@4xl:hyphens-manual"]);
  });
});

describe.each(["en", "sv"])("a game box in the day, in %s", (language) => {
  it("lets no hour line under it show through", () => {
    setLanguage(language);
    const box = /class="(?:[^"]* )?(relative w-full [^"]*)"/.exec(grid("day", [match]))![1]!;
    const classes = box.split(" ");
    // A colour of its own that hides what is under it, and none that is half seen through
    expect([
      classes.includes("bg-surface"),
      classes.filter((name) => /^bg-[a-z-]+\/\d+$/.test(name)),
    ]).toEqual([true, []]);
  });
});

/** Three games at once, or with a practice among them. */
const atOnce = (kinds: CalendarEvent["kind"][]) =>
  kinds.map((kind, index) => ({ ...match, id: index + 1, kind }));

describe.each([
  ["en", "3 games", "3 events"],
  ["sv", "3 matcher", "3 aktiviteter"],
])("the count of a calendar's games, in %s", (language, games, events) => {
  /** What the counts of a week's button or a month's day say, seen and read out. */
  const counts = (view: "week" | "month", kinds: CalendarEvent["kind"][]) => {
    setLanguage(language);
    return grid(view, atOnce(kinds)).match(/3 (games|matcher|events|aktiviteter)/g);
  };

  it("says games on a week's counting button", () => {
    expect(counts("week", ["match", "cup", "match"])).toEqual([games, games]);
  });

  it("says games of a month's day", () => {
    expect(counts("month", ["match", "cup", "match"])).toEqual([games]);
  });

  it("says events where not all of them are games", () => {
    expect(counts("week", ["match", "practice", "match"])).toEqual([events, events]);
  });
});

describe("an event's form with something typed", () => {
  const fields = { title: "Derby", venue: "" } as Parameters<typeof unsaved>[0];

  it("is unsaved only while a field differs from what it opened with", () => {
    expect([
      unsaved(fields, fields),
      unsaved({ ...fields, venue: "Hall" }, fields),
      unsaved({ ...fields }, fields),
    ]).toEqual([false, true, false]);
  });

  it.each([
    ["en", "The changes to Derby are not saved. Discard them?", ["Cancel", "Discard changes"]],
    [
      "sv",
      "Ändringarna i Derby är inte sparade. Vill du kasta dem?",
      ["Avbryt", "Kasta ändringarna"],
    ],
  ])("is asked about before it is discarded, in %s", (language, question, answers) => {
    setLanguage(language);
    const html = renderToStaticMarkup(
      h(UnsavedQuestion, { title: "Derby", onDiscard() {}, onKeep() {} }),
    );
    expect([
      html.includes(question),
      [...html.matchAll(/<button[^>]*><span>([^<]*)<\/span>/g)].map(([, word]) => word),
    ]).toEqual([true, answers]);
  });
});
