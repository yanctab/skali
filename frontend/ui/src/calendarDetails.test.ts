import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it, vi } from "vitest";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import { EventDetails, readDescription } from "../../../tiles/calendar/frontend/src/EventDetails";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import { views } from "../../../tiles/calendar/frontend/src/view";

const practice: CalendarEvent = {
  id: 1,
  origin: "svenskalag",
  kind: "practice",
  status: "scheduled",
  team: "",
  home: null,
  away: null,
  series: null,
  title: "Open practice",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:30:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "",
};
const match: CalendarEvent = {
  ...practice,
  id: 2,
  origin: "manual",
  kind: "match",
  status: "scheduled",
  team: "F11",
  title: "Derby",
  home: "Home Side",
  away: "Away Side",
  series: "League 3",
  gathers_at: "2098-09-01T17:15:00+02:00",
  venue: "North Hall",
};
const changes = { onAdd() {}, onEdit() {}, onDelete() {} };

afterEach(() => setLanguage("en"));

const details = (event: CalendarEvent, description = "", may = false) =>
  renderToStaticMarkup(
    h(EventDetails, { event, description, changes: may ? changes : undefined, onClose() {} }),
  );

/** The names and values of the rows. */
const rows = (html: string) =>
  [...html.matchAll(/<dt[^>]*>(.*?)<\/dt><dd[^>]*>(.*?)<\/dd>/g)].map(
    ([, name, value]) => `${name}: ${value!.replace(/<[^>]*>/g, "")}`,
  );

it("has a button that opens each event in all four views", () => {
  const unopened = views.flatMap((view) => {
    const html = renderToStaticMarkup(
      h(CalendarViews, {
        view,
        date: "2098-09-01",
        events: [practice, match],
        onOpen() {},
        onView() {},
        onDate() {},
      }),
    );
    const names = [...html.matchAll(/<button[^>]*>.*?<\/button>/g)].map(([button]) => button);
    return ["Open practice", "Home Side – Away Side"]
      .filter((title) => !names.some((button) => button.includes(title)))
      .map((title) => `${view}: ${title}`);
  });
  expect(unopened).toEqual([]);
});

it("shows all that an event has", () => {
  const html = details(match, "Bring a ball", true);
  expect([html.includes(">Derby<"), rows(html)]).toEqual([
    true,
    [
      "Team: F11",
      "Home team: Home Side",
      "Away team: Away Side",
      "Series: League 3",
      "Day: Monday 1 September 2098",
      "Starts: 18:00",
      "Ends: 19:30",
      "Gathering: 17:15",
      "Venue: North Hall",
      "Description: Bring a ball",
      "Source: Added in skali",
    ],
  ]);
  expect(html).toContain(">Match<");
  expect(html).not.toContain("Cancelled");
});

it("leaves no row for what an event lacks", () => {
  expect(rows(details(practice))).toEqual([
    "Day: Monday 1 September 2098",
    "Starts: 18:00",
    "Ends: 19:30",
    "Source: Imported",
  ]);
});

it("says that an event lasts all day, over which days, and that it is cancelled", () => {
  const camp = {
    ...practice,
    status: "cancelled" as const,
    all_day: true,
    starts_at: "2098-09-01T00:00:00+02:00",
    gathers_at: "2098-09-01T00:00:00+02:00",
    ends_at: "2098-09-03T00:00:00+02:00",
  };
  const html = details(camp);
  expect([rows(html).slice(0, 2), html.includes(">Cancelled<")]).toEqual([
    ["Day: Monday 1 September 2098 – Tuesday 2 September 2098", "Time: All day"],
    true,
  ]);
});

it("tells the day of the start and of the end of an event over more days", () => {
  const cup = { ...practice, ends_at: "2098-09-02T12:00:00+02:00" };
  expect(rows(details(cup)).slice(0, 2)).toEqual([
    "Starts: Monday 1 September 2098, 18:00",
    "Ends: Tuesday 2 September 2098, 12:00",
  ]);
});

it("is written in Swedish where that is chosen", () => {
  setLanguage("sv");
  const html = details(match, "Ta med boll", true);
  expect(rows(html).map((row) => row.split(":")[0])).toEqual([
    "Lag",
    "Hemmalag",
    "Bortalag",
    "Serie",
    "Dag",
    "Börjar",
    "Slutar",
    "Samling",
    "Plats",
    "Beskrivning",
    "Källa",
  ]);
  expect(html).toContain(">Redigera<");
  expect(html).toContain(">Stäng<");
});

it("has edit and delete for those who may, of an event added in skali only", () => {
  const has = (html: string) => [html.includes(">Edit<"), html.includes(">Delete<")];
  expect([
    has(details(match, "", true)),
    has(details(match)),
    has(details({ ...match, origin: "svenskalag" }, "", true)),
  ]).toEqual([
    [true, true],
    [false, false],
    [false, false],
  ]);
});

it("reads the description through the routes of the tile", async () => {
  type Read = (moduleId: string, path: string) => Promise<{ description: string }>;
  const readModule = vi.fn<Read>(async () => ({ description: "Words" }));
  const client = { readModule } as never;
  const read = await Promise.all(
    ["", "/team", "/games"].map((prefix) => readDescription(client, "calendar", prefix, 7)),
  );
  expect([read, readModule.mock.calls.map(([, path]) => path)]).toEqual([
    ["Words", "Words", "Words"],
    ["/events/7/description", "/team/events/7/description", "/games/events/7/description"],
  ]);
});
