import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { FilterControls } from "../../../tiles/calendar/frontend/src/FilterControls";
import {
  eventsPath,
  filtersLabel,
  noFilter,
  startDay,
  type Filter,
} from "../../../tiles/calendar/frontend/src/query";

const seasons = [
  { name: "HT-98", starts_on: "2098-07-01", ends_on: "2098-12-31" },
  { name: "VT-98", starts_on: "2098-01-01", ends_on: "2098-06-30" },
];
const first = { earlier: false, offset: 0 };
const page = "limit=50&offset=0";

it("offers the teams, season, kinds, origins and club events", () => {
  const html = renderToStaticMarkup(
    h(FilterControls, { filter: noFilter, teams: ["F11", "P12"], seasons, onChange() {} }),
  );
  const offered = [
    ...["All teams", "All seasons", "HT-98", "VT-98"],
    ...["Match", "Cup", "Practice", "Event", "Svenskalag", "skali", "Show club events"],
  ];
  expect(offered.filter((text) => !html.includes(`${text}<`))).toEqual([]);
});

it("says which teams a saved filter has picked, in the closed control", () => {
  const filter = { ...noFilter, teams: ["P12", "F11"] };
  const html = renderToStaticMarkup(
    h(FilterControls, { filter, teams: ["F11", "F13", "P12"], seasons, onChange() {} }),
  );
  expect([html.match(/F1\d|P12/g), html.includes("All teams")]).toEqual([["F11", "P12"], false]);
});

it("asks for what the filters say", () => {
  const filter = {
    teams: ["P12", "F11"],
    coaches: [],
    season: "HT-98",
    kinds: ["match" as const, "cup" as const],
    origins: ["manual" as const],
    club: false,
    clashes: false,
    otherHalls: false,
    links: [],
  };
  expect(eventsPath("/events", "2098-09-01", first, filter)).toBe(
    `/events?from=2098-09-01&${page}&team=P12&team=F11&season=HT-98&kind=match&kind=cup&origin=manual&club=false`,
  );
});

it("asks for every origin when both or neither is ticked", () => {
  const asked = (origins: ("svenskalag" | "manual")[]) =>
    eventsPath("/events", "2098-09-01", first, { ...noFilter, origins });
  const all = `/events?from=2098-09-01&${page}`;
  expect([asked([]), asked(["svenskalag", "manual"])]).toEqual([all, all]);
});

it("starts a season that is over at its first day, and another one today", () => {
  const starts = ["VT-98", "HT-98", ""].map((season) => startDay(season, seasons, "2098-09-01"));
  expect(starts).toEqual(["2098-01-01", "2098-09-01", "2098-09-01"]);
});

it("says in the closed part how many filters narrow the list", () => {
  const all: Filter = {
    teams: ["P12", "P9"],
    coaches: [],
    season: "HT-27",
    kinds: ["match", "cup"],
    origins: ["manual"],
    club: false,
    clashes: false,
    otherHalls: false,
    links: [],
  };
  expect([
    filtersLabel(noFilter, {}),
    filtersLabel({ ...noFilter, season: "HT-27", club: false }, {}),
    filtersLabel(all, {}),
    // The team calendar asks for its team
    filtersLabel({ ...noFilter, teams: ["P12"] }, { needsTeam: true }),
    filtersLabel(all, { needsTeam: true }),
  ]).toEqual(["Filters", "Filters (2)", "Filters (5)", "Filters", "Filters (4)"]);
});
