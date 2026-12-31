import { ApiError } from "@skali/client";
import type { TilePageProps } from "@skali/kit";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { GameChangesForm, marginOf } from "../../../tiles/calendar/frontend/src/GameChangesTab";
import type { Draft } from "../../../tiles/calendar/frontend/src/requests";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import {
  BlockedDrafts,
  sendRefusal,
  ToAsk,
  type Blocked,
} from "../../../tiles/calendar/frontend/src/SendRequest";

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
const draft: Draft = { id: 4, game, suggestions: [{ date: "2098-09-08" }], comment: "" };
const client = {} as TilePageProps["client"];
const nothing = () => {};

const text = (html: string) => html.replace(/<[^>]*>/g, " ");

afterEach(() => setLanguage("en"));

it("offers to send the drafts, and nothing with none", () => {
  const drawn = (drafts: Draft[]) =>
    renderToStaticMarkup(
      h(ToAsk, { client, moduleId: "calendar", drafts, onOpen: nothing, onChanged: nothing }),
    );

  expect([text(drawn([draft])).includes("Send request"), drawn([]).includes("button")]).toEqual([
    true,
    false,
  ]);
});

it.each([
  [409, "no_responsible", "no responsible user is set"],
  [409, "responsible_unavailable", "can no longer get requests"],
  [502, "mail_failed", "Your drafts are kept"],
  [400, "nothing_to_send", "no drafts to send"],
  [500, null, "could not be sent"],
])("says what kept a request with %s %s from being sent", (status, reason, said) => {
  expect(sendRefusal(new ApiError(status, reason))).toContain(said);
});

const filling = {
  team: "P12",
  title: "A game",
  home: null,
  away: null,
  starts_at: "2098-09-08T11:00:00+02:00",
  all_day: false,
  mark: "clash" as const,
  asked: false,
  drafted: true,
};

it("lists each draft that stops the sending, with why and the red suggestions", () => {
  const blocked: Blocked[] = [
    {
      id: 4,
      game,
      why: "clash",
      verdicts: [
        { colour: "green", games: [], too_short: false },
        { colour: "red", games: [filling], too_short: false },
      ],
    },
    { id: 5, game: { ...game, home: "Club P9" }, why: "game_gone", verdicts: [] },
  ];

  const said = text(renderToStaticMarkup(h(BlockedDrafts, { blocked, onRemove: nothing })));

  const parts = [
    "Nothing was sent",
    "Club F11 – North IF",
    "No room",
    "Suggestion 2",
    "in another of your drafts",
    "Club P9 – North IF",
    "no longer in the calendar",
    "Remove this draft",
  ];
  expect([parts.filter((part) => !said.includes(part)), said.includes("Suggestion 1")]).toEqual([
    [],
    false,
  ]);
});

const users = [{ id: 3, name: "Hanna Handler" }];
const form = (responsible: number | null, offered = users) =>
  renderToStaticMarkup(
    h(GameChangesForm, {
      settings: { responsible, margin: 45, users: offered },
      save: async () => {},
    }),
  );

it("has the responsible user and the margin, as they are set", () => {
  const html = form(3);

  expect([
    html.includes('<option value="3" selected="">Hanna Handler</option>'),
    html.includes('value="45"'),
    text(html).includes("can no longer get requests"),
  ]).toEqual([true, true, false]);
});

it("says when the responsible user can no longer get requests, or nobody can", () => {
  expect([
    text(form(9)).includes("can no longer get requests"),
    text(form(null, [])).includes("nobody to pick"),
  ]).toEqual([true, true]);
});

it("takes a margin of whole minutes from 0 to 240", () => {
  expect(["0", "240", "45", "", "241", "-1", "2.5"].map(marginOf)).toEqual([
    0,
    240,
    45,
    null,
    null,
    null,
    null,
  ]);
});

it("is in Swedish where that is the language", () => {
  setLanguage("sv");

  expect(text(form(3))).toContain("Ansvarig");
});
