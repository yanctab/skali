import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  CalendarTeamList,
  choose,
  type Choice,
  type Pairs,
} from "../../../tiles/calendar/frontend/src/TeamsTab";

/** What is saved while these happen to a team list whose stored value is by name. */
function saved(...events: Choice[]): string[] {
  let draft: Parameters<typeof choose>[0] = null;
  const saves: string[] = [];
  for (const event of events) {
    const next = choose(draft, "", event);
    draft = next.moved;
    if (next.save !== undefined) saves.push(next.save);
  }
  return saves;
}

const key = (key: string, altKey = false): Choice => ({ type: "key", key, altKey });
const change = (value: string): Choice => ({ type: "change", value });
const leave: Choice = { type: "leave" };

describe("a team list on the calendar's Teams tab", () => {
  it("saves nothing while the arrow keys move through it", () => {
    expect(saved(key("ArrowDown"), change("1"), key("ArrowDown"), change("2"))).toEqual([]);
  });

  it.each(["ArrowRight", "PageDown", "PageUp", "Home", "End", "p"])(
    "saves nothing while %s moves through it",
    (name) => {
      expect(saved(key(name), change("1"))).toEqual([]);
    },
  );

  it.each([
    ["Enter", key("Enter")],
    ["leaving the list", leave],
  ])("saves the team it was moved to on %s, once", (_, choice) => {
    const moved = [key("ArrowDown"), change("1"), key("ArrowDown"), change("2")];
    expect(saved(...moved, choice, leave)).toEqual(["2"]);
  });

  it("saves nothing on Escape, or when it was moved back to what is stored", () => {
    expect(saved(key("ArrowDown"), change("1"), key("Escape"), leave)).toEqual([]);
    expect(saved(key("ArrowDown"), change("1"), key("ArrowUp"), change(""), leave)).toEqual([]);
  });

  it("saves at once what is picked with a pointer or in the opened list", () => {
    expect(saved({ type: "pointer" }, change("2"))).toEqual(["2"]);
    expect(saved(key(" "), change("1"))).toEqual(["1"]);
    expect(saved(key("ArrowDown", true), change("none"))).toEqual(["none"]);
  });
});

const pairs: Pairs = {
  teams: [
    { name: "P12 Vit", team_id: 1, by_hand: false, name_match: 1, coaches: [] },
    { name: "P12 White", team_id: 1, by_hand: true, name_match: null, coaches: [] },
    { name: "U19", team_id: 2, by_hand: false, name_match: 2, coaches: [] },
    { name: "F11", team_id: null, by_hand: false, name_match: null, coaches: [] },
    { name: "F12", team_id: null, by_hand: false, name_match: null, coaches: [] },
  ],
  roster: [
    { id: 1, name: "P12-vit", group: "Youth" },
    { id: 2, name: "U19", group: "" },
  ],
};

/** Each row of the list, by its calendar team. */
function rows(language: string) {
  setLanguage(language);
  try {
    const markup = renderToStaticMarkup(
      h(CalendarTeamList, {
        pairs,
        pair: async () => {},
        recolour: async () => {},
        teamsOpen: true,
      }),
    );
    return markup.split("<li").slice(1);
  } finally {
    setLanguage("en");
  }
}

it.each([
  ["en", ["also paired with P12 White.", "also paired with P12 Vit."]],
  ["sv", ["också kopplat till P12 White.", "också kopplat till P12 Vit."]],
])("notes on both rows that two calendar teams are one team, in %s", (language, notes) => {
  const [first, second, ...others] = rows(language);
  expect([first!.includes(notes[0]!), second!.includes(notes[1]!)]).toEqual([true, true]);
  expect(others.join("")).not.toMatch(/also paired|också kopplat/);
});

it.each(["en", "sv"])("gives every team list the same width, in %s", (language) => {
  const widths = rows(language).map(
    (row) => row.match(/<div class="([^"]*)"><div><label[^>]*><span[^>]*>(?:Team|Lag)/)?.[1],
  );
  expect(widths).toEqual(pairs.teams.map(() => "w-full sm:w-88"));
});

it.each(["en", "sv"])("gives every colour list the same width, in %s", (language) => {
  const widths = rows(language).map(
    (row) => row.match(/<div class="([^"]*)"><div><label[^>]*><span[^>]*>(?:Colour|Färg)/)?.[1],
  );
  expect(widths).toEqual(pairs.teams.map(() => "w-full sm:w-40"));
});
