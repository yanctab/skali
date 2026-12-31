import { ApiError } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { History, Latest, refusal, Start } from "../../../tiles/teams/frontend/src/SyncStatus";

const run = {
  id: 2,
  started: "2026-03-02T12:00:00Z",
  ended: "2026-03-02T12:01:00Z",
  started_by: 1,
  started_by_name: "Robin Example",
  status: "done" as const,
  added: 0,
  updated: 0,
  delisted: 0,
  returned: 0,
  errors: [] as string[],
  teams: {
    added: [] as string[],
    updated: [] as string[],
    delisted: [] as string[],
    returned: [] as string[],
    without_coaches: [] as string[],
    lost_coaches: [] as string[],
    lost_practices: [] as string[],
  },
  unread: [] as {
    team_id: number;
    team: string;
    lines: { line: string; practice: boolean }[];
  }[],
};

/** What a reader sees, without the tags. */
const text = (markup: string) => markup.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ");

const card = (of: Parameters<typeof Latest>[0]["run"]) =>
  renderToStaticMarkup(h(Latest, { run: of, now: "2026-03-02T12:00:42Z" }));

const start = (hasSource: boolean, running: boolean) =>
  renderToStaticMarkup(h(Start, { hasSource, running, waiting: false, onStart: () => {} }));

describe("a sync that is going", () => {
  it("says how many pages are read and left, and which one it is at", () => {
    const shown = text(
      card({
        ...run,
        status: "running",
        ended: null,
        progress: { read: 7, left: 13, current_page: "/teams/girls-11" },
      }),
    );
    expect(shown).toMatch(/Team pages read 7 Left to read 13 .*Now at \/teams\/girls-11/);
  });
});

describe("Sync now", () => {
  it.each([
    ["while a sync is running", true, true, "A sync is running"],
    ["when no source is saved", false, false, "save the address of the team list"],
  ])("is off %s, and the page says why", (_, hasSource, running, why) => {
    const markup = start(hasSource, running);
    // `aria-disabled` while a sync runs, so that the button keeps the focus
    const off = /<button[^>]* (disabled=""|aria-disabled="true")/.test(markup);
    expect([off, text(markup).includes(why)]).toEqual([true, true]);
  });

  it("says each reason the server refuses in words of its own", () => {
    const said = ["sync_running", "no_source"].map((reason) => refusal(new ApiError(409, reason)));
    expect(new Set([...said, refusal(new ApiError(500, null))]).size).toBe(3);
  });
});

describe("a sync that has ended", () => {
  it("shows what it changed and could not read, each team's lines under its name", () => {
    const shown = text(
      card({
        ...run,
        status: "done_with_errors",
        added: 1,
        updated: 1,
        errors: ["Gentlemen (/teams/gentlemen): the site has no page at the address"],
        teams: {
          added: ["Juniors"],
          updated: ["Ladies division 3"],
          delisted: [],
          returned: [],
          without_coaches: ["Summer camp"],
          lost_coaches: ["Girls 11"],
          lost_practices: ["Boys 13"],
        },
        unread: [
          { team_id: 1, team: "Girls 9", lines: [{ line: "Onsdag 17-18.30", practice: true }] },
          { team_id: 2, team: "Ladies", lines: [{ line: "we meet outside", practice: false }] },
        ],
      }),
    );
    expect(shown).toMatch(
      new RegExp(
        [
          "Girls 9 Onsdag 17-18.30",
          "Ladies we meet outside",
          "Had coaches, now none",
          "Girls 11",
          "Had practices, now none",
          "Boys 13",
          "1 page failed",
          "Gentlemen \\(/teams/gentlemen\\): the site has no page at the address",
          "1 team added",
          "Juniors",
          "1 team updated",
          "Ladies division 3",
          "1 team without coaches",
          "Summer camp",
        ].join(".*"),
      ),
    );
  });

  it("says of a failed one why, and that nothing changed", () => {
    const shown = text(
      card({ ...run, status: "failed", errors: ["there are no teams on the list"] }),
    );
    expect(shown).toMatch(/Failed .*there are no teams on the list .*Nothing changed/);
  });
});

describe("earlier syncs", () => {
  it("say when, by whom, how each ended and the counts, also of a deleted user", () => {
    const shown = text(
      renderToStaticMarkup(
        h(History, {
          runs: [{ ...run, added: 3, updated: 1, started_by_name: "a deleted account" }],
        }),
      ),
    );
    expect(shown).toMatch(
      /2 Mar .*Started by a deleted account .*Done .*Ended 2 Mar .*3 added, 1 updated/,
    );
  });
});

describe("the coaches a sync could not link", () => {
  const not_linked = [
    { team: "Youth Red", coach: "Bo Berg", why: "several_users" as const },
    { team: "Youth Red", coach: "Cia Example", why: "no_user" as const },
    { team: "Seniors", coach: "Kim Sample", why: "no_user" as const },
  ];

  it("are named, those with a name that several users have first", () => {
    expect(text(card({ ...run, not_linked }))).toMatch(
      /Coaches not linked to a user .*Bo Berg, Youth Red .*2 coaches whose name no user has .*Cia Example, Youth Red .*Kim Sample, Seniors/,
    );
  });

  it("are not spoken of when there are none", () => {
    expect(text(card({ ...run, not_linked: [] }))).not.toContain("not linked");
  });
});
