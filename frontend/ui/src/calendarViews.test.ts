import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { pages } from "../../../tiles/calendar/frontend/src";
import { CalendarViews, focusPicked } from "../../../tiles/calendar/frontend/src/CalendarViews";
import { periodPath } from "../../../tiles/calendar/frontend/src/query";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import { period, step, views, type View } from "../../../tiles/calendar/frontend/src/view";

const practice: CalendarEvent = {
  id: 1,
  origin: "svenskalag",
  kind: "practice",
  status: "scheduled",
  team: "P12",
  home: null,
  away: null,
  series: null,
  title: "Träning",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:30:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "North Hall",
};
const match: CalendarEvent = {
  ...practice,
  id: 2,
  kind: "match",
  title: "Match",
  home: "Home Side",
  away: "Away Side",
};

const shown = (view: View) =>
  renderToStaticMarkup(
    h(CalendarViews, {
      view,
      date: "2098-09-01",
      events: [practice, match],
      onView() {},
      onDate() {},
    }),
  );

it("renders the same events in the four views", () => {
  const missing = views.flatMap((view) =>
    ["Träning", "Home Side – Away Side"]
      .filter((title) => !shown(view).includes(title))
      .map((title) => `${view}: ${title}`),
  );
  expect([views, missing]).toEqual([["list", "day", "week", "month"], []]);
});

it("has the list by day where a week has no room", () => {
  expect(shown("week")).toMatch(/<div class="@2xl:hidden">.*Monday 1 September 2098.*<\/div>/);
});

it("has previous, next and today in every view but the list", () => {
  const nav = (view: View) =>
    ["Previous", "Today", "Next"].every((word) => shown(view).includes(`>${word}<`));
  expect(views.map(nav)).toEqual([false, true, true, true]);
});

it("steps a day, a week or a month back and on", () => {
  expect(
    (["day", "week", "month"] as const).map((view) => [
      step(view, "2027-01-31", -1),
      step(view, "2027-01-31", 1),
    ]),
  ).toEqual([
    ["2027-01-30", "2027-02-01"],
    ["2027-01-24", "2027-02-07"],
    ["2026-12-31", "2027-02-28"],
  ]);
});

it("reads the whole period of a view, the whole weeks of a month", () => {
  const paths = (["day", "week", "month"] as const).map((view) =>
    periodPath("/events", period(view, "2027-08-18")),
  );
  expect(paths).toEqual([
    "/events?from=2027-08-18&to=2027-08-18",
    "/events?from=2027-08-16&to=2027-08-22",
    "/events?from=2027-07-26&to=2027-09-05",
  ]);
});

it("opens the club calendar in the week and the game schedule in the list", () => {
  const selected = (route: string, tileId: string) => {
    // Rendered without effects, so nothing is read: the client is never used
    const props = { client: {}, moduleId: "calendar", tileId, params: {} };
    const html = renderToStaticMarkup(h(pages[route]!, props as TilePageProps));
    return /aria-selected="true"[^>]*>([^<]*)</.exec(html)?.[1];
  };
  expect([selected("/calendar", "calendar"), selected("/calendar/games", "games")]).toEqual([
    "Week",
    "List",
  ]);
});

it("keeps the seven columns away from a narrow week that is still being read", () => {
  const props = { view: "week" as const, date: "2098-09-01", onView() {}, onDate() {} };
  const html = renderToStaticMarkup(h(CalendarViews, { ...props, events: null }));
  expect(html).toContain('<div class="hidden @2xl:block">');
});

it("shows three events at once in a week as a button for their day", () => {
  const events = [1, 2, 3].map((id) => ({ ...practice, id }));
  const props = { view: "week" as const, date: "2098-09-01", onView() {}, onDate() {} };
  const html = renderToStaticMarkup(h(CalendarViews, { ...props, events }));
  expect(html).toContain('aria-label="3 events at 18:00, Monday 1 September: show the day"');
});

it("can give the focus to the day it says it shows", () => {
  expect(shown("day")).toMatch(/<p tabindex="-1"[^>]*>Monday 1 September 2098</);
});

it("gives the focus to a day once after it was picked, and not otherwise", () => {
  const picked = { current: false };
  let focused = 0;
  const title = { focus: () => focused++ } as unknown as HTMLElement;
  const ref = focusPicked(picked);
  ref(title);
  picked.current = true;
  ref(null);
  ref(title);
  ref(title);
  expect(focused).toBe(1);
});
