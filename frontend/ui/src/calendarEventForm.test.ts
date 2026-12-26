import { ApiError, createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import {
  dayToAdd,
  newFields,
  readMayEdit,
  refusal,
  values,
} from "../../../tiles/calendar/frontend/src/eventFields";
import { noFilter, type Filter } from "../../../tiles/calendar/frontend/src/query";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import { views } from "../../../tiles/calendar/frontend/src/view";

const imported: CalendarEvent = {
  id: 1,
  origin: "svenskalag",
  kind: "practice",
  status: "scheduled",
  team: "P12",
  home: null,
  away: null,
  series: null,
  title: "Imported practice",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:30:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "North Hall",
};
const added: CalendarEvent = { ...imported, id: 2, origin: "manual", title: "Added practice" };

const changes = { onAdd() {}, onEdit() {}, onDelete() {} };

/** The names of the buttons that change an event, as a view has them. */
function buttons(view: (typeof views)[number], holder: boolean): string[] {
  const html = renderToStaticMarkup(
    h(CalendarViews, {
      view,
      date: "2098-09-01",
      events: [imported, added],
      changes: holder ? changes : undefined,
      onView() {},
      onDate() {},
    }),
  );
  const found = html.matchAll(/>(Edit|Delete)<span class="sr-only"> ([^<]*)</g);
  return [...new Set([...found].map(([, action, title]) => `${action} ${title}`))];
}

it("has edit and delete of the events added in skali in every view, for holders only", () => {
  const changed = ["Edit Added practice", "Delete Added practice"];
  expect(views.map((view) => [buttons(view, true), buttons(view, false)])).toEqual(
    views.map(() => [changed, []]),
  );
});

it("asks the calendar, not the panel, whether the reader may change events", async () => {
  const asked: string[] = [];
  const client = createClient(async (input) => {
    asked.push(String(input));
    return Response.json({ may_edit: true });
  });
  expect([await readMayEdit(client, "calendar", "/team"), asked]).toEqual([
    true,
    ["/api/modules/calendar/team/may-edit"],
  ]);
});

it("fills in the day, the time and the team of the view", () => {
  const filled = (filter: Partial<Filter>, preset = {}, time?: string) => {
    const from = { preset, date: "2098-09-03", time, filter: { ...noFilter, ...filter } };
    const { kind, startsAt, endsAt, team } = newFields(from);
    return [kind, startsAt, endsAt, team];
  };
  const at = (time: string) => `2098-09-03T${time}`;
  expect([
    filled({}),
    filled({}, {}, "16:00"),
    // The team calendar, with two teams picked
    filled({ teams: ["P12", "F11"] }, { needsTeam: true }),
    // The club calendar, filtered to one team, and to two
    filled({ teams: ["P12"], kinds: ["practice"] }),
    filled({ teams: ["P12", "F11"] }),
    // The game schedule
    filled({}, { kinds: ["match", "cup"] }),
    filled({}, {}, "23:00"),
  ]).toEqual([
    ["event", at("18:00"), at("19:00"), ""],
    ["event", at("16:00"), at("17:00"), ""],
    ["event", at("18:00"), at("19:00"), "P12"],
    ["practice", at("18:00"), at("19:00"), "P12"],
    ["event", at("18:00"), at("19:00"), ""],
    ["match", at("18:00"), at("19:00"), ""],
    ["event", at("23:00"), "2098-09-04T00:00", ""],
  ]);
});

it("adds on the day the list starts, whatever period was browsed before", () => {
  expect(views.map((view) => dayToAdd(view, "2098-09-01", "2098-11-20"))).toEqual([
    "2098-09-01",
    "2098-11-20",
    "2098-11-20",
    "2098-11-20",
  ]);
});

it("sends the gathering as a time of the day of the start, and a game's fields only", () => {
  const fields = {
    ...newFields({ preset: {}, date: "2098-09-03", filter: noFilter }),
    title: "Friendly",
    home: "Example Club",
    gathering: "17:15",
  };
  expect(
    (["match", "practice"] as const).map((kind) => {
      const { home, gathers_at } = values({ ...fields, kind });
      return [home, gathers_at];
    }),
  ).toEqual([
    ["Example Club", "2098-09-03T17:15"],
    [null, null],
  ]);
});

it("says that the reader may no longer change the calendar when a save is forbidden", () => {
  expect(refusal(new ApiError(403, null))).toBe("You may no longer change the calendar.");
});
