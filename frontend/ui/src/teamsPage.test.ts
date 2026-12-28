import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { TeamList, type Team } from "../../../tiles/teams/frontend/src/TeamsPage";

/** The words of the page, one piece for each element's text. */
const words = (teams: Team[]) =>
  renderToStaticMarkup(h(TeamList, { teams }))
    // A colon in a row's lead has a span of its own and is read with its time
    .replaceAll('<span class="normal-nums">:</span>', ":")
    .split(/<[^>]*>/)
    .map((piece) => piece.trim())
    .filter((piece) => piece !== "");

const team = (name: string, group: string): Team => ({
  name,
  group,
  coaches: [],
  practices: [],
});

it("shows each team under its group, with coaches, roles and practices", () => {
  const red: Team = {
    ...team("Youth Red", "Youth"),
    coaches: [{ name: "Anna Example", role: "Tränare" }],
    practices: [
      {
        weekday: "monday",
        starts_at: "17:00",
        ends_at: "18:30",
        venue: "North hall",
        note: "every other week",
      },
      { weekday: "sunday", starts_at: "10:00", ends_at: "11:00", venue: "", note: "" },
    ],
  };
  const shown = words([red]);
  expect(shown).toEqual([
    "Youth",
    "Youth Red",
    "Anna Example",
    "Tränare",
    "17:00",
    "to",
    "18:30",
    "Monday",
    "North hall",
    "every other week",
    "10:00",
    "to",
    "11:00",
    "Sunday",
  ]);
});

it("keeps the groups in the order of the list, and names the teams that have none", () => {
  const shown = words([team("A", "Youth"), team("B", "Seniors"), team("C", "")]);
  expect(shown.filter((word) => !word.startsWith("No "))).toEqual([
    "Youth",
    "A",
    "Seniors",
    "B",
    "Other teams",
    "C",
  ]);
});

it("says so when a team has no coach or no practice", () => {
  expect(words([team("Walking group", "")])).toEqual([
    "Walking group",
    "No coach listed",
    "No practice times listed",
  ]);
});

it("says so when there are no teams", () => {
  expect(words([])).toEqual(["There are no teams yet."]);
});

it("sorts the teams of a group by name, counting the numbers in them", () => {
  const teams = [team("P10", "Youth"), team("alfa", "Youth"), team("P2", "Youth")];
  expect(words(teams).filter((word) => !word.startsWith("No "))).toEqual([
    "Youth",
    "alfa",
    "P2",
    "P10",
  ]);
});
