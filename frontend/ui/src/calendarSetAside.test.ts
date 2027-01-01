import { setLanguage } from "@skali/kit/language";
import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { GameClashes } from "../../../tiles/calendar/frontend/src/Clashes";
import type {
  CalendarEvent,
  Clashes,
  SetAside,
} from "../../../tiles/calendar/frontend/src/schedule";
import { buttons } from "../../kit/src/testButtons";

const game = (id: number, team: string, title: string): CalendarEvent => ({
  id,
  origin: "svenskalag",
  kind: "match",
  status: "scheduled",
  team,
  home: null,
  away: null,
  series: null,
  title,
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T20:00:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "North Hall",
});

const derby = game(1, "P12", "Derby");
const final = game(2, "F11", "Final");
const count = { games: 2, clashing: 2 };
const coaches = {};

const clashing: Clashes = {
  games: [
    {
      ...derby,
      clash: "clash",
      clashes: [{ with: 2, mark: "clash", coaches: [], may_set_aside: true }],
    },
    {
      ...final,
      clash: "clash",
      clashes: [{ with: 1, mark: "clash", coaches: [], may_set_aside: true }],
    },
  ],
  coaches,
  count,
};

const pair = (given: Partial<SetAside> = {}): SetAside => ({
  games: [derby, final],
  mark: "tight",
  by: "Sara Lind",
  at: "2098-01-02T12:00:00+01:00",
  may_undo: true,
  ...given,
});

const setAside = (given?: Partial<SetAside>): Clashes => ({
  games: [],
  coaches,
  count,
  set_aside: [pair(given)],
});

afterEach(() => setLanguage("en"));

const changes: unknown[] = [];
const aside = {
  saving: null,
  failed: null,
  change: (method: string, one: number, other: number) => changes.push([method, one, other]),
};

const shown = (clashes: Clashes, given: object = { aside }) =>
  GameClashes({ event: derby, clashes, onShow() {}, ...given }) as ReactElement;

const html = (clashes: Clashes, given?: object) => renderToStaticMarkup(shown(clashes, given));

/** The text without its markup. */
const text = (markup: string) => markup.replace(/<[^>]*>/g, "");

const press = (clashes: Clashes, label: string) => {
  changes.length = 0;
  const pressed = buttons(shown(clashes)).filter((button) =>
    text(renderToStaticMarkup(button)).startsWith(label),
  );
  for (const button of pressed) button.props.onClick();
  return changes;
};

it("offers to set a clash aside to who may, and says what that does", () => {
  expect(text(html(clashing))).toContain("Set aside the Clash with Final");
  expect(text(html(clashing))).toContain("Can you handle a clash? Set it aside");
});

it("offers nothing to who may not set the clash aside", () => {
  const theirs: Clashes = {
    ...clashing,
    games: clashing.games.map((one) => ({
      ...one,
      clashes: one.clashes.map((clash) => ({ ...clash, may_set_aside: false })),
    })),
  };
  expect(html(theirs)).not.toContain("Set aside");
});

it("sets the pair aside from Set aside", () => {
  expect(press(clashing, "Set aside")).toEqual([["PUT", 1, 2]]);
});

it("folds a set-aside pair away with its mark's word, who set it aside and when", () => {
  const markup = html(setAside());
  expect(markup).toMatch(/<details><summary[^>]*>Set aside \(1\)</);
  expect(text(markup)).toContain("Tight with this game. Set aside by Sara Lind on 2 Jan.");
  expect(text(markup)).toContain("No clash counts for this game.");
  expect(markup).not.toContain(">Tight<");
});

it("does not name who set it aside to a visitor", () => {
  const markup = html(setAside({ by: undefined, may_undo: false }), {});
  expect(text(markup)).toContain("Set aside by a coach on 2 Jan.");
  expect(markup).not.toContain("Undo");
});

it("undoes from Undo, which says what it undoes", () => {
  expect(text(html(setAside()))).toContain("Undo setting aside the Tight with Final");
  expect(press(setAside(), "Undo")).toEqual([["DELETE", 1, 2]]);
});

it("holds the button that waits", () => {
  const markup = html(clashing, { aside: { ...aside, saving: 2 } });
  expect(markup).toMatch(/aria-disabled="true"[^>]*><span>Set aside</);
});

it.each([
  ["PUT", "The clash could not be set aside. Try again."],
  ["DELETE", "The clash could not be brought back. Try again."],
])("says what failed where %s did", (failed, message) => {
  expect(text(html(clashing, { aside: { ...aside, failed } }))).toContain(message);
});

it("is written in Swedish where that is chosen", () => {
  setLanguage("sv");
  const both = text(html(clashing) + html(setAside()));
  const words = [
    "Klarar du en krock? Lägg den åt sidan",
    "Lägg åt sidan krocken med Final",
    "Lagda åt sidan (1)",
    "Snävt med den här matchen. Lagd åt sidan av Sara Lind den 2 jan.",
    "Ångra att det snäva med Final lades åt sidan",
    "Ingen krock räknas för den här matchen.",
  ];
  expect(words.filter((word) => !both.includes(word))).toEqual([]);
});
