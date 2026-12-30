import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { openCalendar } from "../../../tiles/calendar/frontend/src/CalendarPage";
import { ClashCounters } from "../../../tiles/calendar/frontend/src/Clashes";
import { SchedulePicks } from "../../../tiles/calendar/frontend/src/FilterControls";
import {
  clashesList,
  clashesPath,
  emptyText,
  eventsPath,
  noFilter,
  periodPath,
  pickedTeams,
} from "../../../tiles/calendar/frontend/src/query";
import { buttons } from "../../kit/src/testButtons";

const coaches = [
  { name: "Bo Ek", teams: ["F11", "P9"] },
  { name: "Kim Berg", teams: ["F11", "P12"] },
];
const kim = { ...noFilter, coaches: ["Kim Berg"] };
const picks = (filter = noFilter, given = coaches) =>
  renderToStaticMarkup(h(SchedulePicks, { filter, coaches: given, onChange() {} }));

it("offers the coaches as chips, with each pick standing", () => {
  const html = picks(kim);
  expect([html.includes(">Coaches<"), html.includes('aria-label="Remove Kim Berg"')]).toEqual([
    true,
    true,
  ]);
});

it("offers no coach chips where there are no coaches to pick, as for a visitor", () => {
  expect(picks(noFilter, [])).not.toContain(">Coaches<");
});

it("asks for the games and the clashes of the picked coaches and teams", () => {
  const filter = { ...kim, teams: ["P9"] };
  expect([
    eventsPath("/games", "2098-09-01", { earlier: false, offset: 0 }, filter),
    clashesPath(filter),
    clashesPath(noFilter),
  ]).toEqual([
    "/games?from=2098-09-01&limit=50&offset=0&team=P9&coach=Kim+Berg",
    "/games/clashes?team=P9&coach=Kim+Berg",
    "/games/clashes",
  ]);
});

it("takes the picked teams and the picked coaches' teams as what is picked", () => {
  expect([pickedTeams({ ...kim, teams: ["P9"] }, coaches), pickedTeams(noFilter, coaches)]).toEqual(
    [["P9", "F11", "P12"], []],
  );
});

it("drops a saved coach that is no longer there when the page opens", async () => {
  const client = {
    readModule: async (_module: string, path: string) => {
      if (path === "/games/coaches") return { coaches };
      throw new Error("not read");
    },
  } as unknown as TilePageProps["client"];
  const filter = { ...noFilter, coaches: ["Kim Berg", "Gone"] };
  const saved = { read: async () => ({ filter, view: "list" as const }) };
  const opened = await openCalendar(client, "calendar", "/games", saved, true);
  expect([opened.shown?.filter.coaches, opened.coaches]).toEqual([["Kim Berg"], coaches]);
});

it("offers the Clashes and Same day in different halls boxes, also to a visitor", () => {
  const html = picks({ ...noFilter, clashes: true }, []);
  expect([
    html.includes(">Clashes<"),
    html.includes(">Same day in different halls<"),
    html.match(/checked=""/g)?.length,
  ]).toEqual([true, true, 1]);
});

it("asks the list for the ticked boxes", () => {
  const filter = { ...noFilter, clashes: true, otherHalls: true };
  expect(periodPath("/games", { from: "2098-09-01", to: "2098-09-07" }, filter)).toBe(
    "/games?from=2098-09-01&to=2098-09-07&clashes=true&other_halls=true",
  );
});

it("says that no games match where a ticked box leaves the list empty", () => {
  expect([
    emptyText("games", { ...noFilter, clashes: true }, {}),
    emptyText("games", { ...noFilter, otherHalls: true }, {}),
  ]).toEqual(["No games match the filters.", "No games match the filters."]);
});

it("counts the games and those with a clash", () => {
  const html = renderToStaticMarkup(
    h(ClashCounters, { count: { games: 12, clashing: 3 }, onShow() {} }),
  );
  expect(html).toMatch(/>Games<\/dt><dd[^>]*>12<.*>With a clash<\/dt><dd[^>]*>3</);
});

it("asks for the count of everything that narrows the list but the boxes", () => {
  const filter = {
    ...noFilter,
    season: "HT-98",
    kinds: ["cup" as const],
    origins: ["manual" as const],
    clashes: true,
  };
  expect(clashesPath(filter)).toBe("/games/clashes?season=HT-98&kind=cup&origin=manual");
});

it("opens the list with Clashes ticked from the Clashes button", () => {
  let opened: unknown;
  const element = ClashCounters({
    count: { games: 12, clashing: 3 },
    onShow: () => (opened = clashesList(kim)),
  });
  const [button] = buttons(element);
  button!.props.onClick();
  expect([renderToStaticMarkup(element).includes(">Clashes</span></button>"), opened]).toEqual([
    true,
    { view: "list", filter: { ...kim, clashes: true } },
  ]);
});
