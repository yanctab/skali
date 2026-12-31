import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ledBy, LedTeams } from "../../../tiles/teams/frontend/src/LeadTeams";
import type { AdminTeam } from "../../../tiles/teams/frontend/src/TeamsTab";

const user = {
  id: 7,
  name: "Bo Berg",
  status: "registered" as const,
  added: "2026-03-04T12:00:00Z",
};

const team = (id: number, name: string, linked: boolean, over: Partial<AdminTeam> = {}) => ({
  id,
  name,
  group: "Youth",
  status: "active" as const,
  manual: false,
  practices: [],
  coaches: linked ? [{ id: id * 10, manual: false, name: "Bo Berg", role: "Ledare", user }] : [],
  ...over,
});

const teams: AdminTeam[] = [
  team(1, "Youth Red", true),
  team(2, "Youth Blue", false),
  team(3, "Summer camp", true, { status: "removed" }),
];

describe("the Lead teams view", () => {
  it("has ticked the active teams where the user is a coach", () => {
    expect(ledBy(teams, user.id)).toEqual([1]);
  });

  it("has a box for each active team, under its group", () => {
    const markup = renderToStaticMarkup(h(LedTeams, { user, teams, onSave: async () => {} }));
    const boxes = [...markup.matchAll(/<input[^>]*type="checkbox"[^>]*>/g)];
    expect(boxes.map(([box]) => box.includes('checked=""'))).toEqual([false, true]);
    expect(markup.replace(/<[^>]*>/g, " ")).toMatch(/Youth .*Youth Blue .*Youth Red/);
  });
});

it("says that a coach with a name of their own stays when a team is unticked", () => {
  const markup = renderToStaticMarkup(h(LedTeams, { user, teams, onSave: async () => {} }));
  expect(markup).toContain("one with a name of their own stays");
});
