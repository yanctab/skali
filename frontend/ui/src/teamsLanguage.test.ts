import { setLanguage } from "@skali/kit/language";
import { ApiError } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { AdminPage } from "../../../tiles/teams/frontend/src/AdminPage";
import { entryRefusal } from "../../../tiles/teams/frontend/src/entries";
import { EntryForm } from "../../../tiles/teams/frontend/src/EntryForm";
import {
  ElsewhereQuestion,
  refusal as sourceRefusal,
  SourceForm,
} from "../../../tiles/teams/frontend/src/SourceForm";
import {
  History,
  Latest,
  refusal as syncRefusal,
  Start,
  SyncStatus,
  UnreadLine,
} from "../../../tiles/teams/frontend/src/SyncStatus";
import { TeamForm } from "../../../tiles/teams/frontend/src/TeamForm";
import { TeamList, TeamsPage, type Team } from "../../../tiles/teams/frontend/src/TeamsPage";
import {
  EntryQuestion,
  KeepQuestion,
  Question,
  refusal,
  Roster,
  type AdminTeam,
  type Editing,
} from "../../../tiles/teams/frontend/src/TeamsTab";

/** What people have written, and names, which no language changes. */
const written = [
  "Youth Red",
  "Youth",
  "Walking group",
  "Anna Example",
  "Kim Sample",
  "Tränare",
  "North Hall",
  "every other week",
  "Girls 11",
  "Boys 9",
  "Head coaches",
  "Robin Example",
  "Tisdagar 18-19.30 i hallen",
  "Page Girls 11 did not answer",
  "/teams/girls-11",
  "North Hall, every other week",
];

/** A name, and a word that Swedish writes as English does. */
const same = ["Svenskalag", "Hall"];

/** What a person reads or hears in the markup: its texts and the texts in its attributes. */
const words = (markup: string) =>
  [...markup.matchAll(/>([^<]+)<| (?:alt|aria-label|placeholder|title)="([^"]+)"/g)]
    .map((found) => (found[1] ?? found[2]).trim())
    .filter((text) => /\p{L}/u.test(text));

/** The words that are the same in Swedish as in English, and are nobody's own. */
function english(markup: () => string): string[] {
  const shown = (language: string) => {
    setLanguage(language);
    return words(markup());
  };
  try {
    const inEnglish = shown("en");
    return shown("sv").filter(
      (text) => inEnglish.includes(text) && ![...written, ...same].includes(text),
    );
  } finally {
    setLanguage("en");
  }
}

const red: Team = {
  name: "Youth Red",
  group: "Youth",
  coaches: [{ name: "Anna Example", role: "Tränare" }],
  practices: [
    {
      weekday: "monday",
      starts_at: "17:00",
      ends_at: "18:00",
      venue: "North Hall",
      note: "every other week",
    },
  ],
};
const walking: Team = { name: "Walking group", group: "", coaches: [], practices: [] };

const client = { readModule: () => new Promise<never>(() => {}) };

describe("the Teams page in the chosen language", () => {
  it.each([
    ["before the teams are read", () => h(TeamsPage, { client } as never)],
    ["with teams", () => h(TeamList, { teams: [red, walking] })],
    ["with no team", () => h(TeamList, { teams: [] })],
  ])("leaves no English text in Swedish %s", (_, page) => {
    expect(english(() => renderToStaticMarkup(page()))).toEqual([]);
  });
});

const admin = (id: number, over: Partial<AdminTeam> = {}): AdminTeam => ({
  id,
  name: "Youth Red",
  group: "Youth",
  status: "active",
  manual: false,
  coaches: [
    { id: 10, manual: true, name: "Kim Sample", role: "Tränare", user: null },
    {
      id: 11,
      manual: false,
      name: "Anna Example",
      role: "Tränare",
      user: { id: 7, name: "Anna Example", status: "active", added: "2026-03-04T12:00:00Z" },
    },
  ],
  practices: [{ id: 20, manual: true, ...red.practices[0] }],
  ...over,
});

const nothing = () => {};
const saveNothing = async () => null;

const roster = (teams: AdminTeam[], editing: Editing = null) =>
  h(Roster, {
    teams,
    editing,
    onEdit: nothing,
    onSave: saveNothing,
    onSaveEntry: saveNothing,
    links: {
      readUsers: () => new Promise<never>(() => {}),
      onLink: saveNothing,
      onRegister: saveNothing,
      onUnlink: saveNothing,
    },
    onDeleteEntry: nothing,
    onRemove: nothing,
    onKeep: nothing,
    onRestore: nothing,
  });

const asked = { onConfirm: nothing, onCancel: nothing };
const manual = { manual: true, coaches: [], practices: [] };

describe("Teams settings and the Teams tab in the chosen language", () => {
  it.each([
    ["before anything is read", () => h(AdminPage, { client, moduleId: "teams" } as never)],
    [
      "with active, delisted, removed and manual teams",
      () =>
        roster([
          admin(1),
          admin(2, { status: "delisted" }),
          admin(3, { status: "removed" }),
          admin(4, { group: "", ...manual }),
        ]),
    ],
    ["with no team", () => roster([])],
    ["with every team delisted", () => roster([admin(2, { status: "delisted" })])],
    ["with every team removed", () => roster([admin(3, { status: "removed" })])],
    ["while a team is added", () => roster([], "add")],
    ["while a team is changed", () => roster([admin(1, manual)], 1)],
    ["while a coach is added", () => roster([admin(1)], { kind: "coach", team: 1, entry: null })],
    ["while a coach is changed", () => roster([admin(1)], { kind: "coach", team: 1, entry: 10 })],
    [
      "while a practice is added",
      () => roster([admin(1)], { kind: "practice", team: 1, entry: null }),
    ],
    [
      "while a practice is changed",
      () => roster([admin(1)], { kind: "practice", team: 1, entry: 20 }),
    ],
    [
      "in the forms by themselves",
      () =>
        h(
          "div",
          null,
          h(EntryForm, {
            kind: "practice",
            heading: "",
            submitLabel: "",
            onSave: saveNothing,
            onCancel: nothing,
          }),
          h(TeamForm, {
            heading: "",
            submitLabel: "",
            values: { name: "", group: "" },
            groups: [],
            onSave: saveNothing,
            onCancel: nothing,
          }),
        ),
    ],
    ["asking to remove a team", () => h(Question, { team: admin(1), ...asked })],
    [
      "asking to remove a delisted team",
      () => h(Question, { team: admin(1, { status: "delisted" }), ...asked }),
    ],
    ["asking to delete a team", () => h(Question, { team: admin(1, manual), ...asked })],
    ["asking to keep a team", () => h(KeepQuestion, { team: admin(1), ...asked })],
    [
      "asking to delete a coach",
      () =>
        h(EntryQuestion, { team: admin(1), kind: "coach", entry: admin(1).coaches[0], ...asked }),
    ],
    [
      "asking to delete a practice",
      () =>
        h(EntryQuestion, {
          team: admin(1),
          kind: "practice",
          entry: admin(1).practices[0],
          ...asked,
        }),
    ],
  ])("leaves no English text in Swedish %s", (_, page) => {
    expect(english(() => renderToStaticMarkup(page()))).toEqual([]);
  });

  it.each([
    "team_unknown",
    "team_not_removed",
    "team_not_delisted",
    "team_crawled",
    "name_empty",
    null,
  ])("says why nothing was done with a team in Swedish: %s", (reason) => {
    const said = () => `<p>${refusal(new ApiError(409, reason), "Youth Red")}</p>`;
    expect(english(said)).toEqual([]);
  });

  it.each([
    "name_empty",
    "weekday_unknown",
    "start_invalid",
    "end_invalid",
    "end_not_after_start",
    "entry_crawled",
    "team_removed",
    "team_unknown",
    "coach_unknown",
    "practice_unknown",
    null,
  ])("says why nothing was done with a coach or practice in Swedish: %s", (reason) => {
    const said = () => `<p>${entryRefusal(new ApiError(409, reason), "Youth Red").words}</p>`;
    expect(english(said)).toEqual([]);
  });
});

const run = {
  id: 2,
  started: "2026-03-02T12:00:00Z",
  ended: "2026-03-02T12:01:00Z",
  started_by: 1,
  started_by_name: "Robin Example",
  status: "done" as const,
  added: 1,
  updated: 2,
  delisted: 1,
  returned: 2,
  errors: ["Page Girls 11 did not answer"],
  teams: {
    added: ["Girls 11"],
    updated: ["Girls 11", "Boys 9"],
    delisted: ["Boys 9"],
    returned: ["Girls 11"],
    without_coaches: ["Boys 9"],
    lost_coaches: ["Girls 11"],
    lost_practices: ["Boys 9"],
  },
  unread: [
    {
      team_id: 1,
      team: "Youth Red",
      lines: [{ line: "Tisdagar 18-19.30 i hallen", practice: true }],
    },
  ],
};
/** The same run with the other number of each count. */
const other = {
  ...run,
  started_by: null,
  added: 2,
  updated: 1,
  delisted: 2,
  returned: 1,
  errors: [...run.errors, ...run.errors],
  teams: {
    ...run.teams,
    added: ["Girls 11", "Boys 9"],
    updated: ["Boys 9"],
    returned: ["Girls 11", "Boys 9"],
    without_coaches: ["Girls 11", "Boys 9"],
  },
  unread: [],
};
const going = {
  ...run,
  status: "running" as const,
  ended: null,
  progress: { read: 1, left: 2, current_page: "/teams/girls-11" },
};

const latest = (of: Parameters<typeof Latest>[0]["run"]) =>
  h(Latest, { run: of, now: "2026-03-02T12:02:05Z", teams: [admin(1)] });
const start = (hasSource: boolean, running: boolean) =>
  h(Start, { hasSource, running, waiting: false, onStart: nothing });
const line = (over: Partial<Parameters<typeof UnreadLine>[0]>) =>
  h(UnreadLine, {
    line: run.unread[0].lines[0],
    team: admin(1),
    open: false,
    added: null,
    onOpen: nothing,
    onCancel: nothing,
    onSave: saveNothing,
    ...over,
  });

const source = {
  address: "",
  coach_headings: ["Head coaches"],
  other_headings: [],
  pause_ms: 1500,
};

describe("the Svenskalag tab in the chosen language", () => {
  it.each([
    [
      "with the form for the source",
      () => h(SourceForm, { source, save: async () => source, crawledTeams: async () => 0 }),
    ],
    [
      "asking about one team on another website",
      () => h(ElsewhereQuestion, { teams: 1, ...asked }),
    ],
    ["asking about several", () => h(ElsewhereQuestion, { teams: 3, ...asked })],
    [
      "before the syncs are read",
      () =>
        h(SyncStatus, {
          client: client as never,
          moduleId: "teams",
          hasSource: true,
          teams: null,
          reload: async () => {},
        }),
    ],
    ["with no address saved", () => start(false, false)],
    ["while a sync runs", () => start(true, true)],
    ["after a sync", () => latest(run)],
    ["after a sync with other counts", () => latest(other)],
    ["after a sync with page errors", () => latest({ ...run, status: "done_with_errors" })],
    ["during a sync", () => latest(going)],
    [
      "while the team list is read",
      () => latest({ ...going, progress: { read: 0, left: 0, current_page: null } }),
    ],
    [
      "while the teams are stored",
      () => latest({ ...going, progress: { read: 3, left: 0, current_page: null } }),
    ],
    ["after a failed sync", () => latest({ ...run, status: "failed" })],
    ["after a sync that was cut off", () => latest({ ...run, status: "interrupted", ended: null })],
    [
      "in the history",
      () =>
        h(History, {
          runs: [
            run,
            { ...other, id: 3 },
            { ...going, id: 4 },
            { ...run, id: 5, status: "failed", ended: null },
          ],
        }),
    ],
    ["beside a line with its form", () => line({ open: true })],
    ["beside a line that was added", () => line({ added: "Kim Sample" })],
    ["beside a line of a team that is gone", () => line({ team: undefined })],
    ["beside a line of a removed team", () => line({ team: admin(1, { status: "removed" }) })],
  ])("leaves no English text in Swedish %s", (_, page) => {
    expect(english(() => renderToStaticMarkup(page()))).toEqual([]);
  });

  it.each(["address_invalid", "coach_headings_empty", "heading_in_both", null])(
    "says in Swedish why the source was not saved: %s",
    (reason) => {
      const said = () => `<p>${sourceRefusal(new ApiError(400, reason))}</p>`;
      expect(english(said)).toEqual([]);
    },
  );

  it.each(["sync_running", "no_source", null])(
    "says in Swedish why a sync was not started: %s",
    (reason) => {
      const said = () => `<p>${syncRefusal(new ApiError(409, reason))}</p>`;
      expect(english(said)).toEqual([]);
    },
  );
});

describe("a practice named in a sentence", () => {
  const question = () =>
    h(EntryQuestion, {
      team: admin(1),
      kind: "practice",
      entry: admin(1).practices[0],
      onConfirm: () => {},
      onCancel: () => {},
    });
  const said = (language: string, page: () => Parameters<typeof renderToStaticMarkup>[0]) => {
    setLanguage(language);
    try {
      return renderToStaticMarkup(page()).replace(/<[^>]+>/g, "");
    } finally {
      setLanguage("en");
    }
  };

  it.each([
    ["sv", "träningen måndag kl. 17:00–18:00 för Youth Red"],
    ["en", "the practice Monday 17:00–18:00 of Youth Red"],
  ])("is asked about with its time as %s writes it", (language, words) => {
    expect(said(language, question)).toContain(words);
  });

  it.each([
    ["sv", "träningen måndag kl. 17:00 i Youth Red"],
    ["en", "practice Monday 17:00 of Youth Red"],
  ])("names its buttons with its time as %s writes it", (language, words) => {
    expect(said(language, () => roster([admin(1)]))).toContain(words);
  });

  it("keeps the time without kl. in its row", () => {
    expect(said("sv", () => roster([admin(1)]))).toContain("Måndag 17:00–18:00");
  });
});
