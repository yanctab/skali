import { ApiError, createClient } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { entryRefusal } from "../../../tiles/teams/frontend/src/entries";
import { AdminPage } from "../../../tiles/teams/frontend/src/AdminPage";
import { TeamList } from "../../../tiles/teams/frontend/src/TeamsPage";
import {
  Question,
  refusal,
  Roster,
  type AdminTeam,
} from "../../../tiles/teams/frontend/src/TeamsTab";
import { SameNameWarning, UserChoice } from "../../../tiles/teams/frontend/src/UserForm";

const team = (id: number, name: string, over: Partial<AdminTeam> = {}): AdminTeam => ({
  id,
  name,
  group: "Youth",
  status: "active",
  manual: false,
  coaches: [],
  practices: [],
  ...over,
});

const teams = [
  team(1, "Youth Red", {
    coaches: [{ id: 10, manual: false, name: "Kim Sample", role: "Ledare", user: null }],
    practices: [
      {
        id: 20,
        manual: false,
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

const manual = team(4, "Walking group", { group: "", manual: true });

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
    const shown = text(roster({ teams }));
    expect(shown).toMatch(
      /Youth Youth Red Coach without user Kim Sample Ledare No user Link user for coach Kim Sample of Youth Red Add coach to Youth Red Monday 17:00–18:00 North Hall, outdoors in May Add practice to Youth Red Remove Youth Red Adults Seniors No coach listed Add coach to Seniors No practice times listed Add practice to Seniors Remove Seniors Removed teams .*Summer camp .*Restore Summer camp/,
    );
  });
});

const roster = (over: Partial<Parameters<typeof Roster>[0]> = {}) =>
  renderToStaticMarkup(
    h(Roster, {
      teams: [...teams, manual],
      editing: null,
      onEdit() {},
      onSave: async () => null,
      onSaveEntry: async () => null,
      links: {
        readUsers: async () => ({ users: [], can_register: false }),
        onLink: async () => null,
        onRegister: async () => null,
        onUnlink: async () => null,
      },
      onDeleteEntry() {},
      onRemove() {},
      onKeep() {},
      onRestore() {},
      ...over,
    }),
  );

describe("a team added by hand", () => {
  it("is marked, and is the only one that is edited and deleted", () => {
    expect(text(roster())).toMatch(
      /Walking group Added by hand No coach listed Add coach to Walking group No practice times listed Add practice to Walking group Edit Walking group Delete Walking group/,
    );
    expect([...roster().matchAll(/Added by hand|>Edit</g)]).toHaveLength(2);
  });

  it("has no mark for members", () => {
    const shown = text(renderToStaticMarkup(h(TeamList, { teams: [manual] })));
    expect(shown).not.toContain("by hand");
  });

  it("is deleted only after a question with the button for what cannot be undone", () => {
    const asked = (about: AdminTeam) =>
      renderToStaticMarkup(h(Question, { team: about, onConfirm() {}, onCancel() {} }));
    expect(text(asked(manual))).toContain("cannot be undone. Cancel Delete team");
    expect(asked(manual)).toContain("bg-danger");
    expect(asked(teams[0])).not.toContain("bg-danger");
  });

  it("can be added when there are no teams yet", () => {
    expect(text(roster({ teams: [] }))).toContain("Add team");
  });

  it.each([
    ["added", "add" as const],
    ["changed", manual.id],
  ])("is %s in a form that says who sees it", (_, editing) => {
    expect(text(roster({ editing }))).toMatch(
      /Name Group .*Everyone with access to the Teams tile sees .*also over MCP/,
    );
  });
});

describe("a change of a team that is refused", () => {
  it.each([
    [404, "team_unknown", "no longer there"],
    [409, "team_not_removed", "is not removed"],
    [409, "team_crawled", "Change it there"],
    [400, "name_empty", "needs a name"],
  ])("says why in words: %i %s", (status, reason, words) => {
    expect(refusal(new ApiError(status, reason), "Youth Red")).toContain(words);
  });
});

describe("the link of a coach to a user", () => {
  const bo = { id: 7, name: "Bo Berg", status: "registered" as const };
  const coach = { id: 10, manual: false, name: "Bo Berg", role: "Ledare", user: null };
  const linked = { ...coach, user: bo };

  it("marks a team only while one of its coaches has no user", () => {
    const of = (coaches: AdminTeam["coaches"]) =>
      text(roster({ teams: [team(1, "Youth Red", { coaches })] }));
    expect(of([linked, { ...coach, id: 11 }])).toContain("Coach without user");
    expect(of([linked])).not.toContain("Coach without user");
    expect(of([linked])).toContain("Linked to Bo Berg Change user for coach Bo Berg");
  });

  it("is not offered for a removed team", () => {
    const removed = team(1, "Summer camp", { status: "removed", coaches: [coach] });
    expect(text(roster({ teams: [removed] }))).not.toMatch(/Coach without user|Link user/);
  });

  const choice = (over: Partial<Parameters<typeof UserChoice>[0]> = {}) =>
    renderToStaticMarkup(
      h(UserChoice, {
        coach,
        users: [bo, { id: 3, name: "Anna Example", status: "active" }],
        canRegister: true,
        onLink: async () => null,
        onRegister: async () => null,
        onUnlink: async () => null,
        onCancel() {},
        ...over,
      }),
    );

  it("offers the users in the order given, those that match first", () => {
    const options = [...choice().matchAll(/<option[^>]*>([^<]*)</g)].map((found) => found[1]);
    expect(options).toEqual(["Choose a user", "Bo Berg (Registered)", "Anna Example (Active)"]);
  });

  it("offers Register to an admin alone, for a coach without a user", () => {
    expect(text(choice())).toContain("Register as new user");
    expect(text(choice({ canRegister: false }))).not.toContain("Register as new user");
    expect(text(choice({ coach: linked }))).not.toContain("Register as new user");
    expect(text(choice({ coach: linked }))).toContain("Remove link");
  });
});

describe.each(["en", "sv"])("Change user, in %s", (language) => {
  it("opens with the user the coach is linked to chosen", () => {
    const user = { id: 3, name: "Anna Example", status: "active" as const };
    setLanguage(language);
    const markup = renderToStaticMarkup(
      h(UserChoice, {
        coach: { name: "Bo Berg", user },
        users: [{ id: 7, name: "Bo Berg", status: "registered" }, user],
        canRegister: true,
        onLink: async () => null,
        onRegister: async () => null,
        onUnlink: async () => null,
        onCancel() {},
      }),
    );
    setLanguage("en");
    const chosen = [...markup.matchAll(/<option value="([^"]*)" selected="">/g)];
    expect(chosen.map((option) => option[1])).toEqual(["3"]);
  });
});

describe.each([
  ["en", "A user with this name already exists: Bo Berg (Registered).", "press Link user"],
  [
    "sv",
    "Det finns redan en användare med det namnet: Bo Berg (Registrerad).",
    "tryck på Koppla användare",
  ],
])("Register for a name that a user has, in %s", (language, names, points) => {
  it("warns, names the user and points to picking them", () => {
    setLanguage(language);
    const shown = text(
      renderToStaticMarkup(
        h(SameNameWarning, { users: [{ id: 7, name: "Bo Berg", status: "registered" }] }),
      ),
    );
    setLanguage("en");
    expect(shown).toContain(names);
    expect(shown).toContain(points);
  });
});

describe.each([
  ["en", "A user with that name is there now."],
  ["sv", "Nu finns det en användare med det namnet."],
])("a Register that the server stops for the name, in %s", (language, words) => {
  it("says why", () => {
    setLanguage(language);
    const wrong = entryRefusal(new ApiError(409, "name_exists"), "Youth Red");
    setLanguage("en");
    expect(wrong.words).toContain(words);
  });
});
