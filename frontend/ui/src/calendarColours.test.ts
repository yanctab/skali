import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { openCalendar } from "../../../tiles/calendar/frontend/src/CalendarPage";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import { EventFacts } from "../../../tiles/calendar/frontend/src/EventDetails";
import { EventList } from "../../../tiles/calendar/frontend/src/EventList";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";

const match: CalendarEvent = {
  id: 1,
  origin: "svenskalag",
  kind: "match",
  status: "scheduled",
  team: "P12",
  home: null,
  away: null,
  series: null,
  title: "Derby",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:30:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "North Hall",
};
const clubDay: CalendarEvent = { ...match, id: 2, kind: "event", team: "", title: "Club day" };
const colours = { P12: 3 as const };

const shown = (view: "day" | "week" | "month", event: CalendarEvent) =>
  renderToStaticMarkup(
    h(CalendarViews, {
      view,
      date: "2098-09-01",
      events: [event],
      colours,
      onView() {},
      onDate() {},
    }),
  );

/** What a reader sees: without what is only said to a screen reader. */
const seen = (html: string) => html.replace(/<span class="sr-only">.*?<\/span>/g, "");

/** The fills and edges that would colour an event by its kind. */
const kindColours = /(bg|border)-(primary|secondary|accent)(-tint)?[ "]/;

it.each(["day", "month"] as const)("draws every event of a %s grey, whatever its kind", (view) => {
  const event = new RegExp(`class="[^"]*border-l-3[^"]*"`, "g");
  const boxes = [match, clubDay].flatMap((shownEvent) => shown(view, shownEvent).match(event)!);
  expect([boxes.length, boxes.filter((box) => kindColours.test(box))]).toEqual([2, []]);
});

it.each(["day", "month"] as const)("gives a team's event its team's colour in a %s", (view) => {
  expect([
    shown(view, match).includes("bg-team-3"),
    shown(view, clubDay).includes("bg-team-"),
  ]).toEqual([true, false]);
});

/** The kind as a grid writes it on an event: small and quiet. */
const written = (html: string, kind: string) => html.includes(`text-badge text-muted">${kind}<`);

it.each(["day", "week"] as const)("writes the kind of each event out in a %s", (view) => {
  expect([written(shown(view, match), "Match"), written(shown(view, clubDay), "Event")]).toEqual([
    true,
    true,
  ]);
});

it("writes no kind on a month's chips, which stay one line", () => {
  expect([
    seen(shown("month", match)).includes(">Match<"),
    seen(shown("month", clubDay)).includes(">Event<"),
  ]).toEqual([false, false]);
});

it("has no key of kind colours under a month, which has none", () => {
  expect(shown("month", match)).not.toContain("<ul");
});

it("gives a row of the list its team's colour", () => {
  const list = (event: CalendarEvent) =>
    renderToStaticMarkup(
      h(EventList, {
        events: [event],
        colours,
        more: false,
        earlier: false,
        onEarlier() {},
        onMore() {},
      }),
    );
  expect([list(match).includes("bg-team-3"), list(clubDay).includes("bg-team-")]).toEqual([
    true,
    false,
  ]);
});

it("reads each team's colour with the teams when a page opens", async () => {
  const client = {
    readModule: async (_module: string, path: string) =>
      path === "/teams" ? { teams: ["P12"], colours } : { seasons: [] },
  } as unknown as TilePageProps["client"];
  const opened = await openCalendar(client, "calendar", "", { read: async () => null });
  expect(opened.colours).toEqual(colours);
});

it("shows the team's colour on the Team row of an event's details", () => {
  const row = (event: CalendarEvent) =>
    renderToStaticMarkup(h(EventFacts, { event, colours, description: "" }))
      .split("<dt")
      .find((shownRow) => shownRow.includes(">Team</dt>")) ?? "";
  expect([row(match).includes("bg-team-3"), row(match).includes("P12")]).toEqual([true, true]);
});
