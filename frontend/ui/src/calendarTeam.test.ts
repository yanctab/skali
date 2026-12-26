import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { pages } from "../../../tiles/calendar/frontend/src";
import { readTeams, teamCalendar } from "../../../tiles/calendar/frontend/src/CalendarPage";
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
    html.includes("Teams</legend>"),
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
  const teams = await readTeams(client, "calendar", teamCalendar.prefix);
  const html = renderToStaticMarkup(h(TeamPicker, { teams, picked: [], onPick() {} }));
  expect([read, html.match(/P\d+/g)]).toEqual([["/team/teams"], ["P9", "P12"]]);
});
