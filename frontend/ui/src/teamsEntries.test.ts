import { ApiError } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { entryRefusal } from "../../../tiles/teams/frontend/src/entries";
import { UnreadLine } from "../../../tiles/teams/frontend/src/SyncStatus";
import { EntryQuestion, Roster, type AdminTeam } from "../../../tiles/teams/frontend/src/TeamsTab";

const youthRed: AdminTeam = {
  id: 1,
  name: "Youth Red",
  group: "Youth",
  status: "active",
  manual: false,
  coaches: [
    { id: 10, manual: false, name: "Anna Example", role: "Tränare", user: null },
    { id: 11, manual: true, name: "Kim Sample", role: "Ledare", user: null },
  ],
  practices: [
    {
      id: 20,
      manual: true,
      weekday: "monday",
      starts_at: "17:00",
      ends_at: "18:00",
      venue: "North Hall",
      note: "",
    },
    {
      id: 21,
      manual: false,
      weekday: "friday",
      starts_at: "17:00",
      ends_at: "18:00",
      venue: "",
      note: "",
    },
  ],
};

/** What a reader sees, without the tags. */
const text = (markup: string) => markup.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ");

const roster = (over: Partial<Parameters<typeof Roster>[0]> = {}) =>
  renderToStaticMarkup(
    h(Roster, {
      teams: [youthRed],
      editing: null,
      onEdit() {},
      onSave: async () => null,
      onSaveEntry: async () => null,
      links: {
        readUsers: () => new Promise<never>(() => {}),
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

describe("the coaches and practices on the Teams tab", () => {
  it("are marked when added by hand, and only those can be changed and deleted", () => {
    expect(text(roster())).toMatch(
      /Coach without user Anna Example Tränare No user Link user for coach Anna Example of Youth Red Kim Sample Ledare No user Link user for coach Kim Sample of Youth Red Added by hand Edit coach Kim Sample of Youth Red Delete coach Kim Sample of Youth Red Add coach to Youth Red Monday 17:00–18:00 North Hall Added by hand Edit practice Monday 17:00 of Youth Red Delete practice Monday 17:00 of Youth Red Friday 17:00–18:00 Add practice to Youth Red Remove Youth Red/,
    );
  });

  it("cannot be added to a removed team", () => {
    const shown = text(roster({ teams: [{ ...youthRed, status: "removed" }] }));
    expect(shown).not.toMatch(/Add coach|Add practice|Edit coach|Delete practice/);
  });

  it.each([
    [
      "coach",
      null,
      /Add coach to Youth Red Name .*Another name is kept as a name only\. Role .*also over MCP/,
    ],
    ["coach", 11, /Edit coach of Youth Red Name .*Role .*also over MCP/],
    [
      "practice",
      null,
      /Add practice to Youth Red Weekday Choose a weekday .*Starts Ends Hall .*Note .*also over MCP/,
    ],
    ["practice", 20, /Edit practice of Youth Red Weekday .*also over MCP/],
  ] as const)("have a %s form, for entry %s, that says who sees it", (kind, entry, shown) => {
    expect(text(roster({ editing: { kind, team: 1, entry } }))).toMatch(shown);
  });

  it.each([
    ["coach", /Delete Kim Sample from Youth Red\? This cannot be undone\. Cancel Delete coach/],
    [
      "practice",
      /Delete the practice Monday 17:00–18:00 of Youth Red\? This cannot be undone\. Cancel Delete practice/,
    ],
  ] as const)("asks before a %s is deleted", (kind, question) => {
    const entry = kind === "coach" ? youthRed.coaches[1] : youthRed.practices[0];
    const markup = renderToStaticMarkup(
      h(EntryQuestion, { team: youthRed, kind, entry, onConfirm() {}, onCancel() {} }),
    );
    expect(text(markup)).toMatch(question);
    expect(markup).toContain("bg-danger");
  });
});

describe("a coach or practice that is refused", () => {
  it.each([
    [400, "name_empty", "name", "needs a name"],
    [400, "weekday_unknown", "weekday", "Choose a weekday"],
    [400, "start_invalid", "starts_at", "starts"],
    [400, "end_invalid", "ends_at", "ends"],
    [400, "end_not_after_start", "ends_at", "later than the start"],
    [409, "entry_crawled", null, "Change it there"],
    [409, "team_removed", null, "Restore it"],
    [404, "team_unknown", null, "no longer there"],
    [404, "coach_unknown", null, "no longer there"],
    [404, "practice_unknown", null, "no longer there"],
  ])("says why in words, at its field: %i %s", (status, reason, field, words) => {
    const wrong = entryRefusal(new ApiError(status, reason), "Youth Red");
    expect([wrong.field, wrong.words.includes(words)]).toEqual([field, true]);
  });
});

const line = (over: Partial<Parameters<typeof UnreadLine>[0]> = {}) =>
  renderToStaticMarkup(
    h(UnreadLine, {
      line: { line: "we meet outside", practice: false },
      team: youthRed,
      open: false,
      added: null,
      onOpen() {},
      onCancel() {},
      onSave: async () => null,
      ...over,
    }),
  );

const weekdayLine = { line: "Onsdag 17-18.30", practice: true };

describe("a line that the sync could not read", () => {
  it.each([
    ["starts with a weekday", weekdayLine, "Add practice"],
    ["does not", { line: "we meet outside", practice: false }, "Add coach"],
  ])("that %s has its button", (_, unread, label) => {
    expect(text(line({ line: unread }))).toContain(label);
  });

  it("stands beside the form of its team, which takes nothing from it", () => {
    const markup = line({ line: weekdayLine, open: true });
    expect(text(markup)).toMatch(/Onsdag 17-18.30 .*Add practice to Youth Red .*also over MCP/);
    const filled = [...markup.matchAll(/<input[^>]* value="([^"]*)"/g)].map((value) => value[1]);
    expect(filled).toEqual(["", "", "", ""]);
    expect(markup).toMatch(/<option value="" selected="">Choose a weekday/);
  });

  it("says after the add what was added", () => {
    const shown = text(line({ added: "Kim Sample is added to Youth Red." }));
    expect(shown).toContain("Kim Sample is added to Youth Red.");
  });

  it.each([
    ["removed", { ...youthRed, status: "removed" as const }, "removed. Restore it"],
    ["gone", undefined, "no longer there"],
  ])("of a team that is %s has no button, and says why", (_, team, why) => {
    const markup = line({ team });
    expect([markup.includes("<button"), text(markup).includes(why)]).toEqual([false, true]);
  });
});
