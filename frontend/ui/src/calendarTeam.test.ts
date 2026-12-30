import type { TilePageProps } from "@skali/kit";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { pages } from "../../../tiles/calendar/frontend/src";
import { readTeams, teamCalendar } from "../../../tiles/calendar/frontend/src/CalendarPage";
import {
  emptyText,
  noFilter,
  nothingPlanned,
  onlyClubEvents,
} from "../../../tiles/calendar/frontend/src/query";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import { TeamPicker } from "../../../tiles/calendar/frontend/src/FilterControls";

// Rendered without effects, so nothing is read: the client is never used
const opened = () => {
  const props = { client: {}, moduleId: "calendar", tileId: "team-calendar", params: {} };
  return renderToStaticMarkup(h(pages["/calendar/team"]!, props as TilePageProps));
};

it("opens the team calendar in the week, with a team picker and no switch for club events", () => {
  const html = opened();
  expect([
    html.includes("Team calendar"),
    /aria-selected="true"[^>]*>Week</.test(html),
    html.includes(">Pick teams<"),
    html.includes("Show club events"),
  ]).toEqual([true, true, true, false]);
});

it("asks for a team while none is picked", () => {
  expect(opened()).toContain("Pick a team");
});

it("fills the team picker from the team calendar's own team names", async () => {
  const read: string[] = [];
  const client = {
    readModule: async (_module: string, path: string) => {
      read.push(path);
      return { teams: ["P12", "P9"] };
    },
  } as unknown as TilePageProps["client"];
  const { teams } = await readTeams(client, "calendar", teamCalendar.prefix);
  const html = renderToStaticMarkup(h(TeamPicker, { teams, picked: ["P12", "P9"], onPick() {} }));
  // In the order of the list, whatever order they were picked in
  expect([read, html.match(/P\d+/g)]).toEqual([["/team/teams"], ["P9", "P12"]]);
});

it("says that nothing is planned for the chosen team or teams", () => {
  const one = { ...noFilter, teams: ["P12"] };
  const two = { ...noFilter, teams: ["P12", "F9"] };
  expect([
    emptyText("events", one, teamCalendar),
    emptyText("events", two, teamCalendar),
    emptyText("events", { ...one, season: "HT-98" }, teamCalendar),
    // The same where the team is picked among the filters
    emptyText("events", one, {}),
    emptyText("games", noFilter, {}),
  ]).toEqual([
    "Nothing planned for this team.",
    "Nothing planned for these teams.",
    "No events match the filters.",
    "Nothing planned for this team.",
    "There are no upcoming games.",
  ]);
});

it("shows the teams of a picker in one closed control, with no box for each", () => {
  const teams = Array.from({ length: 30 }, (_, at) => `Team ${at + 1}`);
  const html = renderToStaticMarkup(h(TeamPicker, { teams, picked: [], onPick() {} }));
  expect([html.includes('type="checkbox"'), html.includes("Team 1")]).toEqual([false, false]);
});

afterEach(() => setLanguage("en"));

const event = (team: string): CalendarEvent => ({
  id: 1,
  origin: "manual",
  kind: "event",
  status: "scheduled",
  team,
  home: null,
  away: null,
  series: null,
  title: "Spring cleaning",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:00:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "",
});

it("tells when the picked teams have nothing and only club events are listed", () => {
  const one = { ...noFilter, teams: ["P12"] };
  const club = [event(""), event("")];
  const all = (filter: typeof one, events: CalendarEvent[]) =>
    onlyClubEvents(filter, { events, ahead: events, more: false });
  expect([
    all(one, club),
    all(one, [event(""), event("P12")]),
    // An empty list has its own words
    all(one, []),
    // Without a team picked the club events are no answer about one
    all(noFilter, club),
  ]).toEqual([true, false, false, false]);
});

it("says nothing of the team while more of the list is ahead, whatever was before", () => {
  const one = { ...noFilter, teams: ["P12"] };
  expect([
    // The next page may have the team's
    onlyClubEvents(one, { events: [event("")], ahead: [event("")], more: true }),
    // What is planned is ahead: a past event of the team, read with Earlier, is not
    onlyClubEvents(one, { events: [event("P12"), event("")], ahead: [event("")], more: false }),
    onlyClubEvents(one, { events: [event("P12")], ahead: [], more: false }),
  ]).toEqual([false, true, true]);
});

it("says nothing of the team while another filter may hide its events", () => {
  const one = { ...noFilter, teams: ["P12"] };
  const shown = { events: [event("")], ahead: [event("")], more: false };
  expect([
    onlyClubEvents({ ...one, kinds: ["event"] }, shown),
    onlyClubEvents({ ...one, season: "HT-98" }, shown),
    onlyClubEvents({ ...one, origins: ["manual"] }, shown),
    onlyClubEvents({ ...one, club: false }, shown),
  ]).toEqual([false, false, false, false]);
});

it("says that nothing is planned for the team in both languages", () => {
  const said = (["en", "sv"] as const).map((code) => {
    setLanguage(code);
    return [nothingPlanned(1), nothingPlanned(2)];
  });
  expect(said).toEqual([
    ["Nothing planned for this team.", "Nothing planned for these teams."],
    ["Inget planerat för det här laget.", "Inget planerat för de här lagen."],
  ]);
});
