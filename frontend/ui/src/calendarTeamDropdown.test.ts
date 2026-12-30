import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { pages } from "../../../tiles/calendar/frontend/src";
import { clubCalendar } from "../../../tiles/calendar/frontend/src/CalendarPage";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import { TeamPicker } from "../../../tiles/calendar/frontend/src/FilterControls";
import {
  emptyText,
  emptyWeekText,
  filtersLabel,
  noFilter,
} from "../../../tiles/calendar/frontend/src/query";

// Rendered without effects, so nothing is read: the client is never used
const clubPage = () => {
  const props = { client: {}, moduleId: "calendar", tileId: "calendar", params: {} };
  return renderToStaticMarkup(h(pages["/calendar"]!, props as TilePageProps));
};

it("has the team dropdown on the Club calendar over the filters, and only there", () => {
  const html = clubPage();
  const at = [...html.matchAll(/>All teams</g)].map((found) => found.index);
  expect([at.length, at[0]! < html.indexOf("<details")]).toEqual([1, true]);
});

it("shows each picked team's colour beside its name in the dropdown", () => {
  const html = renderToStaticMarkup(
    h(TeamPicker, {
      teams: ["F11", "P12"],
      picked: ["F11", "P12"],
      colours: { F11: 2, P12: 3 },
      onPick() {},
    }),
  );
  const order = ["bg-team-2", ">F11", "bg-team-3", ">P12"].map((part) => html.indexOf(part));
  expect(order.every((at, index) => at > (order[index - 1] ?? -1))).toBe(true);
});

it("does not count the teams of the dropdown among the Club calendar's filters", () => {
  expect(filtersLabel({ ...noFilter, teams: ["P12"] }, clubCalendar)).toBe("Filters");
});

const one = { ...noFilter, teams: ["P12"] };
const two = { ...noFilter, teams: ["P12", "F9"] };

it("says that nothing is planned for the teams picked on the Club calendar", () => {
  expect([
    emptyText("events", one, clubCalendar),
    emptyText("events", two, clubCalendar),
    emptyText("events", noFilter, clubCalendar),
    emptyText("events", { ...one, season: "HT-98" }, clubCalendar),
  ]).toEqual([
    "Nothing planned for this team.",
    "Nothing planned for these teams.",
    "There are no upcoming events.",
    "No events match the filters.",
  ]);
});

it("says the same of a week that is a list and has nothing for the picked teams", () => {
  expect([
    emptyWeekText("events", one, clubCalendar),
    emptyWeekText("events", two, clubCalendar),
    emptyWeekText("events", noFilter, clubCalendar),
    emptyWeekText("games", noFilter, {}),
  ]).toEqual([
    "Nothing planned for this team.",
    "Nothing planned for these teams.",
    "There are no events this week.",
    "There are no games this week.",
  ]);
});

it("writes what it is given in a week without events", () => {
  const html = renderToStaticMarkup(
    h(CalendarViews, {
      view: "week",
      date: "2098-09-01",
      events: [],
      emptyWeek: "Nothing planned for this team.",
      onView() {},
      onDate() {},
    }),
  );
  expect(html).toContain("<p>Nothing planned for this team.</p>");
});
