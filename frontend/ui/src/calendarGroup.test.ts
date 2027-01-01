import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { buttons } from "../../kit/src/testButtons";
import { ClashCounters } from "../../../tiles/calendar/frontend/src/Clashes";
import { EventFacts } from "../../../tiles/calendar/frontend/src/EventDetails";
import { GameGroup, GamesWithoutCoach } from "../../../tiles/calendar/frontend/src/Group";
import { SchedulePicks } from "../../../tiles/calendar/frontend/src/FilterControls";
import { noFilter, periodPath } from "../../../tiles/calendar/frontend/src/query";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import {
  clashMarks,
  suggestions,
  type CalendarEvent,
  type Clashes,
} from "../../../tiles/calendar/frontend/src/schedule";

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

const derby = game(1, "F11", "Derby", "10:00");
const final = game(2, "F11", "Final", "12:00");
const away = game(3, "P12", "Away", "10:00");

/** Bo can take the derby; nobody can take the final. */
const clashes: Clashes = {
  games: [],
  coaches: {},
  count: { games: 3, clashing: 0 },
  group: {
    games: [
      {
        ...derby,
        free: ["Bo Ek"],
        busy: [{ coach: "Kim Berg", game: away, hall: false }],
        taken: [],
        suggested: "Bo Ek",
        no_coach: false,
      },
      { ...final, free: [], busy: [], taken: [], suggested: null, no_coach: true },
    ],
  },
};

it("marks a game no picked coach can take and tells each other one's coach", () => {
  const html = renderToStaticMarkup(
    h(CalendarViews, {
      view: "list",
      onView() {},
      date: "2098-09-01",
      onDate() {},
      events: [derby, final],
      marks: clashMarks(clashes),
      notes: suggestions(clashes),
    }),
  );
  expect([html.split(">No coach<").length - 1, html.includes("Suggested coach: Bo Ek")]).toEqual([
    1,
    true,
  ]);
});

const picked = (names: string[]) => ({ ...noFilter, coaches: names });
const two = { ...picked(["Kim Berg", "Bo Ek"]), noCoach: true };
const week = { from: "2098-09-01", to: "2098-09-07" };

it("offers the No coach box with two or more coaches, and asks the list for it", () => {
  const boxes = (names: string[]) =>
    renderToStaticMarkup(
      h(SchedulePicks, { filter: picked(names), coaches: [], onChange() {} }),
    ).includes(">No coach<");
  expect([boxes(["Kim Berg"]), boxes(["Kim Berg", "Bo Ek"])]).toEqual([false, true]);
  expect([
    periodPath("/games", week, two).endsWith("&no_coach=true"),
    periodPath("/games", week, { ...two, coaches: ["Kim Berg"] }).includes("no_coach"),
  ]).toEqual([true, false]);
});

it("counts the games, those without a coach, their days and those with a clash", () => {
  const without = (id: number, day: string) => ({
    ...clashes.group!.games[1]!,
    id,
    starts_at: `${day}T10:00:00+02:00`,
  });
  const group = {
    games: [
      clashes.group!.games[0]!,
      without(2, "2098-09-01"),
      without(4, "2098-09-01"),
      without(5, "2098-09-08"),
    ],
  };
  const html = renderToStaticMarkup(
    h(ClashCounters, { count: { games: 12, clashing: 5 }, group, onShow() {} }),
  );
  const figures = [...html.matchAll(/<dt[^>]*>([^<]*)<\/dt><dd[^>]*>([^<]*)</g)];
  expect(figures.map(([, label, value]) => [label, value])).toEqual([
    ["Games", "12"],
    ["Without a coach", "3"],
    ["Days without a coach", "2"],
    ["With a clash", "5"],
  ]);
});

const facts = (event: CalendarEvent, told = clashes) =>
  renderToStaticMarkup(h(EventFacts, { event, description: "", clashes: told, onShow() {} }));

it("shows the free and busy coaches and the suggestion in a game's details", () => {
  const html = facts(derby);
  expect(
    ["Suggested coach: Bo Ek", "Free: Bo Ek", "Kim Berg", "Away", "North Hall", "10:00"].filter(
      (said) => !html.includes(said),
    ),
  ).toEqual([]);
});

it("says that no coach can take a game, and why each is busy", () => {
  const busy = [{ coach: "Kim Berg", game: away, hall: true }];
  const html = facts(final, {
    ...clashes,
    group: { games: [{ ...final, free: [], busy, taken: [], suggested: null, no_coach: true }] },
  });
  expect(
    [
      "No coach can take this game",
      "None of the coaches is free",
      "Another hall the same day",
    ].filter((said) => !html.includes(said)),
  ).toEqual([]);
});

/** The final without a coach, Bo being free but given the away game. */
const kept = (why: "time" | "hall_limit" | "tight" | "team_halls"): Clashes => ({
  ...clashes,
  group: {
    games: [
      {
        ...final,
        free: ["Bo Ek"],
        busy: [],
        taken: [{ coach: "Bo Ek", game: away, why }],
        suggested: null,
        no_coach: true,
      },
    ],
  },
});

it("tells a free coach's hall limit with their other game, and no overlap", () => {
  const html = facts(final, kept("hall_limit"));
  expect([
    html.includes(
      "Free: Bo Ek, but already in another hall that day (a crowded day allows one hall)",
    ),
    html.includes("Suggested coach: Bo Ek"),
    html.includes("Away"),
    html.includes("at the same time"),
  ]).toEqual([true, true, true, false]);
});

it("says at the same time of a free coach held back by an overlap", () => {
  const html = facts(final, kept("time"));
  expect([
    html.includes("Free: Bo Ek, but busy with another of the group&#x27;s games at the same time"),
    html.includes("another hall"),
  ]).toEqual([true, false]);
});

it.each([
  ["tight", "en", "Free: Bo Ek, but too close in time to another of the group&#x27;s games"],
  ["tight", "sv", "Lediga: Bo Ek, men för tätt inpå en annan av gruppens matcher"],
  ["team_halls", "en", "Free: Bo Ek, but with the same team in another hall that day"],
  ["team_halls", "sv", "Lediga: Bo Ek, men med samma lag i en annan hall den dagen"],
] as const)("tells %s in %s with the other game, and no overlap", (why, language, line) => {
  setLanguage(language);
  const html = facts(final, kept(why));
  setLanguage("en");
  expect([html.includes(line), html.includes("Away"), html.includes("samtidigt")]).toEqual([
    true,
    true,
    false,
  ]);
  expect(html).not.toContain("at the same time");
});

it("says only who is free where nothing is told of them", () => {
  const told = kept("time");
  told.group!.games[0]!.taken = [];
  const html = facts(final, told);
  expect([html.includes("Free: Bo Ek"), html.includes("at the same time")]).toEqual([true, false]);
});

it("tells both reasons in Swedish", () => {
  setLanguage("sv");
  const said = [facts(final, kept("time")), facts(final, kept("hall_limit"))];
  setLanguage("en");
  expect([
    said[0]!.includes("men upptagna av en annan av gruppens matcher samtidigt"),
    said[1]!.includes(
      "Lediga: Bo Ek, men redan i en annan hall den dagen (en dag med många matcher tillåter en hall)",
    ),
  ]).toEqual([true, true]);
});

it("opens a taken coach's other game from Show that game", () => {
  let shown: unknown;
  const element = GameGroup({
    event: final,
    group: kept("hall_limit").group!,
    onShow: (game) => (shown = game),
  });
  buttons(element)[0]!.props.onClick();
  expect(shown).toEqual(away);
});

it("says that an own link's game is not counted as without a coach", () => {
  const html = facts(final, {
    ...clashes,
    group: {
      games: [{ ...final, free: [], busy: [], taken: [], suggested: null, no_coach: false }],
    },
  });
  expect(html).toContain("Own link: not counted as without a coach");
});

it("opens a busy coach's other game from Show that game", () => {
  let shown: unknown;
  const element = GameGroup({
    event: derby,
    group: clashes.group!,
    onShow: (game) => (shown = game),
  });
  buttons(element)[0]!.props.onClick();
  expect(shown).toEqual(away);
});

it("lists the games without a coach, the first twelve", () => {
  const list = (games: number) =>
    renderToStaticMarkup(
      h(GamesWithoutCoach, {
        group: {
          games: [
            clashes.group!.games[0]!,
            ...Array.from({ length: games }, (_, at) => ({
              ...clashes.group!.games[1]!,
              id: 10 + at,
              title: `Left ${at + 1}.`,
            })),
          ],
        },
        onShow() {},
      }),
    );
  const html = list(13);
  expect([
    html.includes("Games without a coach"),
    html.includes("Derby"),
    html.includes("Left 12."),
    html.includes("Left 13."),
    list(0).includes("All games have a coach."),
  ]).toEqual([true, false, true, false, true]);
});
