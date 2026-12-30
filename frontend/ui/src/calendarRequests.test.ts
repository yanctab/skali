import type { TilePageProps } from "@skali/kit";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import {
  AskForm,
  AskForNewTime,
  focusKept,
  RemoveQuestion,
  removeSteps,
  SuggestionVerdict,
} from "../../../tiles/calendar/frontend/src/AskForNewTime";
import { DraftList } from "../../../tiles/calendar/frontend/src/DraftList";
import { EventFacts } from "../../../tiles/calendar/frontend/src/EventDetails";
import {
  checkRows,
  mayAsk,
  removeDraft,
  rowProblem,
  saveDraft,
  type Draft,
  type Mine,
  type Row,
  type Verdict,
} from "../../../tiles/calendar/frontend/src/requests";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";

const game: CalendarEvent = {
  id: 7,
  origin: "svenskalag",
  kind: "match",
  status: "scheduled",
  team: "F11",
  home: "Club F11",
  away: "North IF",
  series: null,
  title: "A game",
  starts_at: "2098-09-01T10:00:00+02:00",
  ends_at: "2098-09-01T11:00:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T09:30:00+02:00",
  venue: "North Hall",
};
const mine: Mine = { teams: ["F11"], any: false, drafts: [] };
const draft: Draft = {
  id: 4,
  game,
  suggestions: [{ date: "2098-09-08", from: "10:00", to: "14:00" }, { date: "2098-09-09" }],
  comment: "The hall is taken",
};
const row = (date: string, from = "", to = ""): Row => ({ date, from, to });
const today = "2098-08-01";

afterEach(() => setLanguage("en"));

/** A client that records what is written, and answers each check green. */
function server() {
  const calls: unknown[] = [];
  const client = {
    postModule: async (_module: string, path: string, body: { suggestions: unknown[] }) => {
      calls.push(["POST", path, body]);
      return { verdicts: body.suggestions.map(() => ({ colour: "green", games: [] })) };
    },
    writeModule: async (_module: string, method: string, path: string, body: unknown) => {
      calls.push([method, path, body]);
    },
  } as unknown as TilePageProps["client"];
  return { calls, client };
}

it("offers a new time of a coming match to its coach and an admin only", () => {
  const cup = { ...game, kind: "cup" as const };
  const off = { ...game, status: "cancelled" as const };
  const now = new Date("2098-08-01T00:00:00Z");
  expect([
    mayAsk(mine, game, now),
    mayAsk({ ...mine, teams: [], any: true }, game, now),
    // A visitor has nothing of their own
    mayAsk(null, game, now),
    mayAsk({ ...mine, teams: ["P12"] }, game, now),
    mayAsk(mine, cup, now),
    mayAsk(mine, off, now),
    mayAsk(mine, game, new Date("2098-09-02T00:00:00Z")),
  ]).toEqual([true, true, false, false, false, false, false]);
});

it("checks each suggestion that can be checked, and answers it in its place", async () => {
  const { calls, client } = server();
  const rows = [row("", "10:00"), row("2098-09-08", "10:00"), row("2098-09-09", "", "12:00")];
  const verdicts = await checkRows(client, "calendar", 7, rows, today);
  expect([calls, verdicts.map((verdict) => verdict?.colour)]).toEqual([
    [
      [
        "POST",
        "/games/requests/check",
        { game: 7, suggestions: [{ date: "2098-09-08", from: "10:00" }] },
      ],
    ],
    [undefined, "green", undefined],
  ]);
});

it("says what is wrong with a suggestion", () => {
  expect([
    rowProblem(row("", "10:00"), today),
    rowProblem(row("2098-07-01"), today),
    rowProblem(row("2098-09-08", "", "12:00"), today),
    rowProblem(row("2098-09-08", "12:00", "12:00"), today),
    rowProblem(row("2098-09-08", "10:00", "12:00"), today),
  ]).toEqual(["date", "past", "from", "to", null]);
});

it("saves the filled suggestions and the comment as a draft of the game", async () => {
  const { calls, client } = server();
  await saveDraft(client, "calendar", 7, [row("2098-09-09"), row("")], "Why");
  expect(calls).toEqual([
    ["PUT", "/games/requests/drafts/7", { suggestions: [{ date: "2098-09-09" }], comment: "Why" }],
  ]);
});

const verdictText = (verdict: Verdict) =>
  renderToStaticMarkup(h(SuggestionVerdict, { verdict })).replace(/<[^>]*>/g, " ");
const filling = {
  team: "P12",
  title: "A game",
  home: "Club P12",
  away: "South BK",
  starts_at: "2098-09-08T11:00:00+02:00",
  all_day: false,
  mark: "clash" as const,
  asked: false,
};

it.each([
  ["green", [], ["Room"]],
  ["orange", [{ ...filling, mark: "tight" as const }], ["Little room", "Tight", "P12"]],
  ["red", [filling], ["No room", "P12", "Club P12 – South BK", "11:00"]],
  ["red", [{ ...filling, asked: true }], ["No room", "asked for in a request"]],
] as const)("tells a %s suggestion in words", (colour, games, words) => {
  const text = verdictText({ colour, games: [...games], too_short: false });
  expect(words.filter((word) => !text.includes(word))).toEqual([]);
});

it("says that the game does not fit a window that is too short", () => {
  const text = verdictText({ colour: "red", games: [], too_short: true });
  expect(text).toContain("does not fit");
});

const ask = (saved?: Draft) =>
  renderToStaticMarkup(
    h(AskForNewTime, { client: server().client, moduleId: "calendar", game, draft: saved }),
  );

it("offers to ask, and shows a draft that is there", () => {
  const html = ask(draft);
  expect([
    ask().includes("Ask for a new time"),
    html.includes("Change the draft"),
    html.includes('aria-label="Draft"'),
  ]).toEqual([true, true, true]);
});

it("shows what may be asked among the facts of the game, and nothing without it", () => {
  const facts = (asking?: () => string) =>
    renderToStaticMarkup(h(EventFacts, { event: game, description: "", asking }));
  expect([facts(() => "ASKING").includes("ASKING"), facts().includes("ASKING")]).toEqual([
    true,
    false,
  ]);
});

it("lists the drafts as games to ask a new time for", () => {
  const html = renderToStaticMarkup(h(DraftList, { drafts: [draft], onOpen: () => {} }));
  const parts = [
    "To ask for a new time",
    "Nothing is sent",
    'aria-label="Draft"',
    "Club F11 – North IF",
    "10:00–14:00",
    "The hall is taken",
  ];
  expect(parts.filter((part) => !html.includes(part))).toEqual([]);
});

it("is in Swedish where that is the language", () => {
  setLanguage("sv");
  const html = renderToStaticMarkup(h(DraftList, { drafts: [draft], onOpen: () => {} }));
  expect(html).toContain("Att be om ny tid för");
});

it("removes a draft by its id, and passes on that it could not", async () => {
  const { calls, client } = server();
  await removeDraft(client, "calendar", 4);
  const failing = {
    writeModule: async () => Promise.reject(new Error("refused")),
  } as unknown as TilePageProps["client"];
  await expect(removeDraft(failing, "calendar", 4)).rejects.toThrow("refused");
  expect(calls).toEqual([["DELETE", "/games/requests/4", undefined]]);
});

it("offers to remove the draft in its form, and nothing to remove without one", () => {
  const form = (saved?: Draft) =>
    renderToStaticMarkup(
      h(AskForm, {
        client: server().client,
        moduleId: "calendar",
        game,
        draft: saved,
        onCancel: () => {},
        onSaved: () => {},
        onRemoved: () => {},
      }),
    );
  expect([form(draft).includes("Remove draft"), form().includes("Remove draft")]).toEqual([
    true,
    false,
  ]);
});

/** The steps of removing a draft, and what they led to. */
function removing() {
  const done: string[] = [];
  const steps = removeSteps(
    (step) => done.push(step),
    () => done.push("removed"),
  );
  return { done, steps };
}

it("removes the draft only after the question is confirmed", () => {
  const asked = removing();
  asked.steps.ask();
  const confirmed = removing();
  confirmed.steps.confirm();
  expect([asked.done, confirmed.done]).toEqual([["asked"], ["closed", "removed"]]);
});

it("removes nothing when the question is cancelled", () => {
  const { done, steps } = removing();
  steps.cancel();
  expect(done).toEqual(["kept"]);
});

it("gives the focus back to Remove draft after a cancel, and only then", () => {
  const focused = (["closed", "asked", "kept"] as const).map((step) => {
    let has = false;
    focusKept(step, { focus: () => (has = true) });
    return has;
  });
  expect(focused).toEqual([false, false, true]);
});

it("asks with the button for what cannot be undone, and not before it is pressed", () => {
  const question = renderToStaticMarkup(
    h(RemoveQuestion, { game, onConfirm: () => {}, onCancel: () => {} }),
  );
  const words = question.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ");
  expect(words).toContain("Remove the draft for Club F11 – North IF on Monday");
  expect(words).toContain("This cannot be undone. Cancel Remove draft");
  expect(question).toContain("bg-danger");
  const form = renderToStaticMarkup(
    h(AskForm, {
      client: server().client,
      moduleId: "calendar",
      game,
      draft,
      onCancel: () => {},
      onSaved: () => {},
      onRemoved: () => {},
    }),
  );
  expect(form).not.toContain("<dialog");
});
