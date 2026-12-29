import { ApiError } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  attempt,
  ElsewhereQuestion,
  type Source,
} from "../../../tiles/teams/frontend/src/SourceForm";
import { History, Latest } from "../../../tiles/teams/frontend/src/SyncStatus";
import {
  KeepQuestion,
  Question,
  refusal,
  Roster,
  type AdminTeam,
} from "../../../tiles/teams/frontend/src/TeamsTab";

/** What a reader sees, without the tags. */
const text = (markup: string) => markup.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ");

const team = (id: number, name: string, status: AdminTeam["status"]): AdminTeam => ({
  id,
  name,
  group: "Youth",
  status,
  manual: false,
  coaches: [],
  practices: [],
});

const roster = (teams: AdminTeam[]) =>
  text(
    renderToStaticMarkup(
      h(Roster, {
        teams,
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
      }),
    ),
  );

describe("a delisted team on the Teams tab", () => {
  it("stands before the other teams, with its two choices", () => {
    expect(roster([team(1, "Youth Red", "active"), team(2, "Youth Blue", "delisted")])).toMatch(
      /Delisted teams .*Youth Blue Youth Keep as manual team Youth Blue Remove Youth Blue .*Youth Red .*Remove Youth Red/,
    );
  });

  it("leaves no claim that every team is removed", () => {
    expect(roster([team(2, "Youth Blue", "delisted")])).not.toContain("Every team is removed");
  });

  it.each([
    ["kept", KeepQuestion, "added as a team of its own"],
    ["removed", Question, "also if it comes back to the team list"],
  ])("is %s only after a question that says what follows", (_, Asked, words) => {
    const about = team(2, "Youth Blue", "delisted");
    const asked = renderToStaticMarkup(h(Asked, { team: about, onConfirm() {}, onCancel() {} }));
    expect(text(asked)).toContain(words);
  });

  it("says in words why a team that is not delisted cannot be kept", () => {
    expect(refusal(new ApiError(409, "team_not_delisted"), "Youth Red")).toContain(
      "is not delisted",
    );
  });
});

const run = {
  id: 2,
  started: "2026-03-02T12:00:00Z",
  ended: "2026-03-02T12:01:00Z",
  started_by: null,
  status: "done" as const,
  added: 0,
  updated: 0,
  delisted: 2,
  returned: 1,
  errors: [],
  teams: {
    added: [],
    updated: [],
    delisted: ["Youth Blue", "Seniors"],
    returned: ["Walkers"],
    without_coaches: [],
    lost_coaches: [],
    lost_practices: [],
  },
  unread: [],
};

describe("the result of a sync", () => {
  it("names the teams that are delisted and back again", () => {
    const shown = text(renderToStaticMarkup(h(Latest, { run, now: run.ended })));
    expect(shown).toMatch(/Delisted 2 .*Youth Blue Seniors .*1 team back on the list .*Walkers/);
  });

  it("counts them in the history", () => {
    const shown = text(renderToStaticMarkup(h(History, { runs: [run] })));
    expect(shown).toContain("0 added, 0 updated, 2 delisted, 1 back on the list.");
  });
});

const source: Source = {
  address: "https://other.example/our-teams",
  coach_headings: ["Coaches"],
  other_headings: [],
  pause_ms: 0,
};

/** Refuses the address unless confirmed, as the server does. */
const save = async (values: Source, confirmed: boolean) => {
  if (!confirmed) throw new ApiError(409, "address_elsewhere");
  return values;
};

describe("an address on another website", () => {
  it("is asked about, with the number of teams it concerns", async () => {
    expect(await attempt(save, async () => 3, source, false)).toEqual({ ask: 3 });
  });

  it("is saved when the admin confirms", async () => {
    expect(await attempt(save, async () => 3, source, true)).toEqual({ saved: source });
  });

  it("has a warning with that number and a choice to save", () => {
    const asked = text(
      renderToStaticMarkup(h(ElsewhereQuestion, { teams: 3, onConfirm() {}, onCancel() {} })),
    );
    expect(asked).toMatch(/another website.* 3 teams .*Cancel Save address/);
  });
});
