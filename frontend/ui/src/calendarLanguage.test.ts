import { ApiError } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  CalendarPage,
  GameSchedulePage,
  TeamCalendarPage,
} from "../../../tiles/calendar/frontend/src/CalendarPage";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import { EventForm } from "../../../tiles/calendar/frontend/src/EventForm";
import { missing, newFields, refusal } from "../../../tiles/calendar/frontend/src/eventFields";
import { EventList } from "../../../tiles/calendar/frontend/src/EventList";
import { FilterControls, TeamPicker } from "../../../tiles/calendar/frontend/src/FilterControls";
import { emptyText, filtersLabel, noFilter } from "../../../tiles/calendar/frontend/src/query";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import { views } from "../../../tiles/calendar/frontend/src/view";

/** What people have written, and names, which no language changes. */
const written = ["Youth Red", "Autumn party", "North Hall", "Spring series", "Red – Blue", "HT-98"];

/** Names, and words that Swedish writes as English does. */
const same = ["Svenskalag", "Skali", "Match", "Cup", "September"];

/** Whether something is left of a text without the names and the words that are the same. */
const translatable = (text: string) =>
  /\p{L}/u.test([...written, ...same].reduce((rest, word) => rest.replaceAll(word, ""), text));

/** What a person reads or hears in the markup: its texts and the texts in its attributes. */
const words = (markup: string) =>
  [...markup.matchAll(/>([^<]+)<| (?:alt|aria-label|placeholder|title)="([^"]+)"/g)]
    .map((found) => (found[1] ?? found[2])!.trim())
    .filter((text) => /\p{L}/u.test(text));

/** The words that are the same in Swedish as in English, and are nobody's own. */
function english(markup: () => string): string[] {
  const shown = (language: string) => {
    setLanguage(language);
    return words(markup());
  };
  try {
    const inEnglish = shown("en");
    return shown("sv").filter((text) => inEnglish.includes(text) && translatable(text));
  } finally {
    setLanguage("en");
  }
}

const event: CalendarEvent = {
  id: 1,
  origin: "manual",
  kind: "event",
  status: "scheduled",
  team: "Youth Red",
  home: null,
  away: null,
  series: null,
  title: "Autumn party",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:30:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T17:30:00+02:00",
  venue: "North Hall",
};
const events: CalendarEvent[] = [
  event,
  { ...event, id: 2, kind: "practice", status: "cancelled" },
  { ...event, id: 3, kind: "cup", all_day: true, ends_at: "2098-09-03T00:00:00+02:00" },
  {
    ...event,
    id: 4,
    kind: "match",
    origin: "svenskalag",
    home: "Red",
    away: "Blue",
    series: "Spring series",
    ends_at: "2098-09-02T19:30:00+02:00",
  },
];

const client = { readModule: () => new Promise<never>(() => {}), me: async () => null };
const nothing = () => {};
const changes = { onAdd: nothing, onEdit: nothing, onDelete: nothing };
const page = { client, moduleId: "calendar", tileId: "calendar" } as never;

const list = (noun: "events" | "games") =>
  h(EventList, {
    events,
    noun,
    earlier: true,
    more: true,
    onEarlier: nothing,
    onMore: nothing,
    changes,
  });

const view = (shown: (typeof views)[number], of: CalendarEvent[] | null = events) =>
  h(CalendarViews, {
    view: shown,
    date: "2098-09-01",
    events: of,
    changes,
    onOpen: nothing,
    onView: nothing,
    onDate: nothing,
  });

const form = (kind: "event" | "match") =>
  h(EventForm, {
    initial: {
      ...newFields({ preset: {}, date: "2098-09-01", filter: noFilter }),
      kind,
    },
    teams: ["Youth Red"],
    submit: "",
    save: async () => {},
    cancel: nothing,
    remove: nothing,
  });

describe("the calendars in the chosen language", () => {
  it.each<[string, () => ReactElement]>([
    ["on the club calendar", () => h(CalendarPage, page)],
    ["on the team calendar", () => h(TeamCalendarPage, page)],
    ["on the game schedule", () => h(GameSchedulePage, page)],
    ["in the list of events", () => list("events")],
    ["in the list of games", () => list("games")],
    ...views.map((shown): [string, () => ReactElement] => [
      `in the ${shown} view`,
      () => view(shown),
    ]),
    ["in a week without events", () => view("week", [])],
    [
      "in the filters",
      () =>
        h(FilterControls, {
          filter: noFilter,
          teams: ["Youth Red"],
          seasons: [{ name: "HT-98", starts_on: "2098-08-01", ends_on: "2098-12-31" }],
          onChange: nothing,
        }),
    ],
    ["with no team to pick", () => h(TeamPicker, { teams: [], picked: [], onPick: nothing })],
    [
      "with teams to pick",
      () => h(TeamPicker, { teams: ["Youth Red"], picked: [], onPick: nothing }),
    ],
    ["in the form of an event", () => form("event")],
    ["in the form of a game", () => form("match")],
  ])("leaves no English text in Swedish %s", (_, shown) => {
    expect(english(() => renderToStaticMarkup(shown()))).toEqual([]);
  });

  const one = { ...noFilter, season: "HT-98" };
  const picked = { ...noFilter, teams: ["Youth Red"] };

  it.each([
    ["over the closed filters", () => filtersLabel(noFilter, {})],
    ["over filters that narrow", () => filtersLabel(one, {})],
    ["of events that no filter lets through", () => emptyText("events", one, {})],
    ["of games that no filter lets through", () => emptyText("games", one, {})],
    ["of no events to come", () => emptyText("events", noFilter, {})],
    ["of no games to come", () => emptyText("games", noFilter, {})],
    ["of a team with nothing", () => emptyText("events", picked, { needsTeam: true })],
    [
      "of a game that lacks its names",
      () => Object.values(missing({ ...form("match").props.initial })).join("</p><p>"),
    ],
  ])("says in Swedish what is said %s", (_, said) => {
    expect(english(() => `<p>${said()}</p>`)).toEqual([]);
  });
});

describe("a refused save or delete of an event", () => {
  it.each([
    [400, "title_empty"],
    [400, "time_invalid"],
    [400, "end_before_start"],
    [404, "event_unknown"],
    [409, "event_imported"],
    [403, null],
    [500, null],
  ])("is explained in Swedish: %s %s", (status, reason) => {
    const said = () => `<p>${refusal(new ApiError(status, reason))}</p>`;
    expect(english(() => said())).toEqual([]);
  });
});
