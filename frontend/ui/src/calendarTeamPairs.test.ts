import { ApiError, type Panel, type PanelTile } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, Fragment } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { refusal } from "../../../tiles/calendar/frontend/src/SyncPage";
import {
  CalendarTeamList,
  pairBody,
  type Pairs,
} from "../../../tiles/calendar/frontend/src/TeamsTab";
import { opensTeamsSettings } from "../../../tiles/calendar/frontend/src/TeamsFirst";

const pairs: Pairs = {
  teams: [
    { name: "P12 Vit", team_id: 1, by_hand: false, name_match: 1, coaches: ["Kim Berg"] },
    { name: "Juniors", team_id: 2, by_hand: true, name_match: null, coaches: [] },
    { name: "F11", team_id: null, by_hand: false, name_match: null, coaches: [] },
    { name: "U17", team_id: null, by_hand: true, name_match: 2, coaches: [] },
  ],
  roster: [
    { id: 1, name: "P12-vit", group: "Youth" },
    { id: 2, name: "U19", group: "" },
  ],
};

const list = (given: Pairs, teamsOpen = true) =>
  renderToStaticMarkup(
    h(CalendarTeamList, {
      pairs: given,
      pair: async () => {},
      recolour: async () => {},
      teamsOpen,
    }),
  );

/** The part of the list for the calendar team `name`. */
const rowOf = (name: string) =>
  list(pairs)
    .split("<li")
    .find((row) => row.includes(`>${name}<`))!;

/** The choice that is made for the calendar team `name`. */
const chosen = (name: string) =>
  rowOf(name).match(/<option value="[^"]*" selected="">([^<]*)</)![1];

it("lists each calendar team with its pair", () => {
  expect([chosen("P12 Vit"), chosen("Juniors"), chosen("F11"), chosen("U17")]).toEqual([
    "By name: P12-vit (Youth)",
    "U19",
    "By name: no team has this name",
    "No team",
  ]);
});

it("marks the unpaired calendar teams, and only those", () => {
  expect(
    ["P12 Vit", "Juniors", "F11", "U17"].map((name) => rowOf(name).includes("Unpaired")),
  ).toEqual([false, false, true, true]);
});

it("names the coaches of a paired team", () => {
  expect([
    rowOf("P12 Vit").includes("Coaches: Kim Berg"),
    rowOf("F11").includes("Coaches"),
  ]).toEqual([true, false]);
});

it("offers every team to pair by hand", () => {
  expect(
    [
      ...rowOf("F11")
        .split("<select")[1]!
        .matchAll(/<option[^>]*>([^<]*)</g),
    ].map((option) => option[1]),
  ).toEqual(["By name: no team has this name", "No team", "P12-vit (Youth)", "U19"]);
});

it("sends a team, no team or the name rule as the admin chose", () => {
  expect([pairBody("U17", "2"), pairBody("U17", "none"), pairBody("U17", "")]).toEqual([
    { team: "U17", team_id: 2 },
    { team: "U17", team_id: null, unpaired: true },
    { team: "U17", team_id: null },
  ]);
});

it("says to set up the teams first, with a link, while there is no team", () => {
  expect(list({ teams: pairs.teams, roster: [] })).toMatch(
    /Set up and sync the teams first\..*href="\/teams\/admin"/,
  );
});

it("says to ask an administrator, without the link, to one who cannot open the teams settings", () => {
  const shown = list({ teams: pairs.teams, roster: [] }, false);

  expect([shown.includes("ask an administrator"), shown.includes("href=")]).toEqual([true, false]);
});

it("says when the calendar has no team yet", () => {
  expect(list({ teams: [], roster: pairs.roster })).toContain("No teams in the calendar yet");
});

const refused = (teamsOpen: boolean) =>
  renderToStaticMarkup(h(Fragment, null, refusal(new ApiError(409, "teams_first"), teamsOpen)));

it("tells why a sync was refused while there is no team, with a link to the teams", () => {
  expect(refused(true)).toMatch(/Set up and sync the teams first\..*href="\/teams\/admin"/);
});

it("tells one who cannot open the teams settings to ask an administrator, in either language", () => {
  const english = refused(false);
  setLanguage("sv");
  const swedish = refused(false);
  setLanguage("en");

  expect([
    english.includes("ask an administrator"),
    swedish.includes("be en administratör"),
    english.includes("href=") || swedish.includes("href="),
  ]).toEqual([true, true, false]);
});

/** A panel with the teams settings in this state, or without them. */
const panel = (teamsAdmin: Partial<PanelTile> | null, admin = false): Panel => {
  const tile = (id: string, more: Partial<PanelTile> = {}): PanelTile => ({
    id,
    module: id.split("-")[0]!,
    title: id,
    description: "",
    icon: null,
    route: `/${id}`,
    state: "available",
    enabled: true,
    section: null,
    note: null,
    ...more,
  });
  const tiles = [tile("calendar-admin"), ...(teamsAdmin ? [tile("teams-admin", teamsAdmin)] : [])];
  return {
    admin,
    name: null,
    label: null,
    heading: null,
    description: null,
    show_welcome: true,
    sections: [{ id: null, title: null, tiles }],
  };
};

it("lets only those open the teams settings to whom the panel gives them", () => {
  expect([
    opensTeamsSettings(panel({})),
    opensTeamsSettings(panel({ state: "not_permitted" })),
    opensTeamsSettings(panel({ state: "login_required" })),
    opensTeamsSettings(panel({ enabled: false }, true)),
    opensTeamsSettings(panel(null, true)),
    opensTeamsSettings(panel(null)),
  ]).toEqual([true, false, false, false, true, false]);
});

it("shows each team's colour and offers the sixteen, by name", () => {
  const row = list({ ...pairs, teams: [{ ...pairs.teams[0]!, colour: 2 }] });
  const colour = row.split("<select").find((select) => select.includes(">Dark blue<"))!;
  expect([
    row.includes('bg-team-2"'),
    [...colour.matchAll(/<option value="(\d+)"/g)].length,
    colour.match(/<option value="[^"]*" selected="">([^<]*)</)![1],
  ]).toEqual([true, 16, "Red"]);
});
