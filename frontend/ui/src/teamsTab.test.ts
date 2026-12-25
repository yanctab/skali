import { ApiError, createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { AdminPage } from "../../../tiles/teams/frontend/src/AdminPage";
import { refusal, Roster, type AdminTeam } from "../../../tiles/teams/frontend/src/TeamsTab";

const team = (id: number, name: string, over: Partial<AdminTeam> = {}): AdminTeam => ({
  id,
  name,
  group: "Youth",
  status: "active",
  coaches: [],
  practices: [],
  ...over,
});

const teams = [
  team(1, "Youth Red", {
    coaches: [{ name: "Kim Sample", role: "Ledare" }],
    practices: [
      {
        weekday: "monday",
        starts_at: "17:00",
        ends_at: "18:00",
        venue: "North Hall",
        note: "outdoors in May",
      },
    ],
  }),
  team(2, "Summer camp", { status: "removed" }),
  team(3, "Seniors", { group: "Adults" }),
];

/** What a reader sees, without the tags. */
const text = (markup: string) => markup.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ");

describe("the Teams tab", () => {
  it("is the first of the settings page", () => {
    const client = createClient(
      async () => Response.json({}),
      () => {},
      () => {},
    );
    const props = { client, moduleId: "teams", tileId: "teams-admin", params: {} };
    const page = renderToStaticMarkup(h(AdminPage, props));
    const tabs = [...page.matchAll(/role="tab"[^>]*>([^<]*)</g)].map((tab) => tab[1]);
    expect(tabs).toEqual(["Teams", "Svenskalag"]);
  });

  it("lists the teams under their groups, with the removed ones apart", () => {
    const shown = text(renderToStaticMarkup(h(Roster, { teams, onRemove() {}, onRestore() {} })));
    expect(shown).toMatch(
      /Youth Youth Red Kim Sample Ledare Monday 17:00–18:00 North Hall, outdoors in May Remove Youth Red Adults Seniors No coach listed No practice times listed Remove Seniors Removed teams .*Summer camp .*Restore Summer camp/,
    );
  });
});

describe("a removal or restore that is refused", () => {
  it.each([
    [404, "team_unknown", "no longer there"],
    [409, "team_not_removed", "is not removed"],
  ])("says why in words: %i %s", (status, reason, words) => {
    expect(refusal(new ApiError(status, reason), "Youth Red")).toContain(words);
  });
});
