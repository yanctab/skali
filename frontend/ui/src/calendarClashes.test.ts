import type { TilePageProps } from "@skali/kit";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import { GameClashes, NextClashes } from "../../../tiles/calendar/frontend/src/Clashes";
import { EventDetails, EventFacts } from "../../../tiles/calendar/frontend/src/EventDetails";
import {
  clashMarks,
  type ClashMarks,
  readClashes,
  type CalendarEvent,
  type Clashes,
  type ClashingGame,
} from "../../../tiles/calendar/frontend/src/schedule";
import { views } from "../../../tiles/calendar/frontend/src/view";
import { buttons } from "../../kit/src/testButtons";

const game = (id: number, team: string, title: string, clock: string): CalendarEvent => ({
  id,
  origin: "svenskalag",
  kind: "match",
  status: "scheduled",
  team,
  home: null,
  away: null,
  series: null,
  title,
  starts_at: `2098-09-01T${clock}:00+02:00`,
  ends_at: "2098-09-01T20:00:00+02:00",
  all_day: false,
  gathers_at: `2098-09-01T${clock}:00+02:00`,
  venue: "North Hall",
});

const derby = game(1, "P12", "Derby", "18:00");
const final = game(2, "F11", "Final", "18:30");
const clashing = (event: CalendarEvent, other: number): ClashingGame => ({
  ...event,
  clash: "clash",
  clashes: [{ with: other, mark: "clash", coaches: ["Kim Berg"] }],
});
const clashes: Clashes = {
  games: [clashing(derby, 2), clashing(final, 1)],
  coaches: { P12: ["Kim Berg"], F11: ["Kim Berg", "Bo Berg"] },
  count: { games: 2, clashing: 2 },
};

afterEach(() => setLanguage("en"));

/** How many clash marks with their word the markup has. */
const marks = (html: string) => html.split(">Clash<").length - 1;

it.each(views)("marks a game that clashes in the %s view", (view) => {
  const html = (given: ClashMarks) =>
    renderToStaticMarkup(
      h(CalendarViews, {
        view,
        date: "2098-09-01",
        events: [derby],
        marks: given,
        onView() {},
        onDate() {},
      }),
    );
  expect([marks(html(clashMarks(clashes))) > 0, marks(html({}))]).toEqual([true, 0]);
});

it("reads the clashes of the game schedule", async () => {
  const client = {
    readModule: async (module: string, path: string) =>
      module === "calendar" && path === "/games/clashes" ? clashes : null,
  } as unknown as TilePageProps["client"];
  expect(await readClashes(client, "calendar")).toEqual(clashes);
});

const facts = (event: CalendarEvent, given: Clashes) =>
  renderToStaticMarkup(
    h(EventFacts, { event, clashes: given, onShow() {}, description: "" } as never),
  );

it("lists the coaches of the game's team in its details", () => {
  expect(facts(final, clashes)).toMatch(/>Coaches<\/dt><dd[^>]*>Kim Berg, Bo Berg</);
});

it("has no coaches row for a visitor, who is told none", () => {
  const unnamed = { games: clashes.games, coaches: {}, count: clashes.count };
  expect(facts(final, unnamed)).not.toContain(">Coaches<");
});

it("lists each clash of the game with its mark and the shared coach", () => {
  const html = facts(derby, clashes);
  expect([marks(html), html.includes("Final"), html.includes("Shared coach: Kim Berg")]).toEqual([
    1,
    true,
    true,
  ]);
});

it("opens the other game from Show that game", () => {
  const shown: number[] = [];
  const element = GameClashes({ event: derby, clashes, onShow: ({ id }) => shown.push(id) });
  for (const button of buttons(element)) button.props.onClick();
  expect([shown, renderToStaticMarkup(element as ReactElement)]).toEqual([
    [2],
    expect.stringContaining("Show that game"),
  ]);
});

it("lists each coming clash once in Next clashes, which opens its first game", () => {
  const shown: number[] = [];
  const element = NextClashes({ clashes, teams: [], onShow: ({ id }) => shown.push(id) });
  for (const button of buttons(element)) button.props.onClick();
  const html = renderToStaticMarkup(element as ReactElement);
  expect([shown, html.includes("Next clashes"), marks(html), html.includes("Final")]).toEqual([
    [1],
    true,
    1,
    true,
  ]);
});

it("lists in Next clashes only the clashes of the picked teams", () => {
  const listed = (teams: string[]) =>
    marks(renderToStaticMarkup(NextClashes({ clashes, teams, onShow() {} }) as ReactElement));
  expect([listed(["F11"]), listed(["P9"]), listed([])]).toEqual([1, 0, 1]);
});

it("says so when no clash is coming", () => {
  const element = NextClashes({
    clashes: { games: [], coaches: {}, count: clashes.count },
    teams: [],
    onShow() {},
  });
  expect(renderToStaticMarkup(element as ReactElement)).toContain("No clashes are coming");
});

it("puts Next clashes beside the calendar while no game is open", () => {
  const html = renderToStaticMarkup(
    h(
      EventDetails,
      { event: null, read: async () => "", onClose() {}, aside: h("p", null, "Beside") } as never,
      "calendar",
    ),
  );
  expect(html).toContain("Beside");
});

it("is written in Swedish where that is chosen", () => {
  setLanguage("sv");
  const html =
    facts(derby, clashes) +
    renderToStaticMarkup(NextClashes({ clashes, teams: [], onShow() {} }) as ReactElement);
  const words = ["Ledare", "Krockar", "Gemensam ledare: Kim Berg", "Visa den matchen"];
  expect([...words, "Kommande krockar"].filter((word) => !html.includes(word))).toEqual([]);
});
