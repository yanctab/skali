import type { TilePageProps } from "@skali/kit";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { MonthGrid } from "../../kit/src/MonthGrid";
import { EventList } from "../../../tiles/calendar/frontend/src/EventList";
import { SchedulePicks } from "../../../tiles/calendar/frontend/src/FilterControls";
import { AcceptForm, HandlerActions } from "../../../tiles/calendar/frontend/src/HandlerActions";
import { eventsPath, noFilter } from "../../../tiles/calendar/frontend/src/query";
import { RequestsOfGame } from "../../../tiles/calendar/frontend/src/RequestFacts";
import {
  acceptedStart,
  movedGames,
  requestMarks,
  requestsAsked,
  takeBack,
  withMoved,
  type SentRequest,
} from "../../../tiles/calendar/frontend/src/requests";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import { BlockedDrafts } from "../../../tiles/calendar/frontend/src/SendRequest";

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
const request: SentRequest = {
  id: 4,
  game,
  games: [7],
  state: "requested",
  agreed_at: null,
  details: {
    mine: true,
    requester: "Kim Berg",
    suggestions: [{ date: "2098-09-08", from: "10:00" }],
    comment: "The hall is taken",
    answer: "",
    offer: null,
  },
};
const accepted: SentRequest = {
  ...request,
  state: "accepted",
  agreed_at: "2098-09-20T18:00:00+02:00",
};
const client = {} as TilePageProps["client"];
const nothing = () => {};
const text = (html: string) => html.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ");

afterEach(() => setLanguage("en"));

it("marks each entry of a game with the state of its newest request", () => {
  const declined = { ...request, id: 3, games: [7, 8], state: "declined" as const };
  const progress = { ...request, id: 5, state: "in_progress" as const };

  expect(requestMarks([progress, declined])).toEqual({
    7: { state: "in-progress" },
    8: { state: "declined" },
  });
});

it("says where an accepted game moves to while it is still at its old time", () => {
  const moved = { ...accepted, game: { ...game, starts_at: accepted.agreed_at! } };

  expect([requestMarks([accepted])[7], requestMarks([moved])[7]]).toEqual([
    { state: "accepted", movesTo: expect.stringContaining("18:00") },
    { state: "accepted" },
  ]);
});

it("draws an outline at the new time, as long as the game, that stands for the game", () => {
  const [outline] = movedGames([accepted]);

  expect(outline).toMatchObject({
    id: -4,
    starts_at: "2098-09-20T18:00:00+02:00",
    ends_at: "2098-09-20T19:00:00+02:00",
    gathers_at: "2098-09-20T17:30:00+02:00",
    moved: game,
  });
  expect(movedGames([request])).toEqual([]);
});

it("lists an outline among the events of its days and teams only", () => {
  const outlines = movedGames([accepted]);
  const shown = (part: { teams?: string[]; from?: string; to?: string }) =>
    withMoved([game], outlines, { teams: [], from: "2098-09-01", ...part }).map(({ id }) => id);

  expect([
    shown({}),
    shown({ teams: ["P12"] }),
    shown({ to: "2098-09-07" }),
    shown({ from: "2098-09-21" }),
  ]).toEqual([[7, -4], [7], [7], [7]]);
});

it("writes the outline in the list as accepted, with no buttons of its own", () => {
  const changes = { onAdd: nothing, onEdit: nothing, onDelete: nothing, onMark: async () => {} };
  const [outline] = movedGames([{ ...accepted, game: { ...game, origin: "manual" } }]);
  const html = renderToStaticMarkup(
    h(EventList, {
      events: [outline!],
      requests: requestMarks([accepted]),
      changes,
      earlier: false,
      more: false,
      onEarlier: nothing,
      onMore: nothing,
    }),
  );

  expect([text(html).includes("New time"), html.includes('aria-label="Accepted')]).toEqual([
    true,
    true,
  ]);
  expect(html).not.toContain("Delete");
});

it("draws an outlined event with no fill", () => {
  const event = {
    id: 1,
    title: "A game",
    startsAt: "2098-09-20T18:00:00+02:00",
    endsAt: "2098-09-20T19:00:00+02:00",
    allDay: false,
    kind: "Match",
    tone: "secondary" as const,
  };
  const drawn = (outline: boolean) =>
    renderToStaticMarkup(
      h(MonthGrid, {
        month: "2098-09",
        events: [{ ...event, outline }],
        today: "2098-09-01",
        onPickDay: nothing,
      }),
    ).includes("border-l-3 px-1 text-badge bg-secondary-tint");

  expect([drawn(false), drawn(true)]).toEqual([true, false]);
});

const facts = (requests: SentRequest[], handles = false) =>
  renderToStaticMarkup(
    h(RequestsOfGame, { client, moduleId: "calendar", requests, handles, onChanged: nothing }),
  );

it("shows a request's state, suggestions and comments", () => {
  const offered = {
    ...request,
    state: "in_progress" as const,
    details: { ...request.details!, answer: "Try this", offer: { date: "2098-10-01" } },
  };
  const said = text(facts([offered]));
  const parts = ["Kim Berg", "gathering 10:00", "The hall is taken", "Try this", "October"];

  expect(parts.filter((part) => !said.includes(part))).toEqual([]);
  expect(facts([offered])).toContain('aria-label="In progress"');
});

it("offers to take back one's own open request, and no other", () => {
  const theirs = { ...request, details: { ...request.details!, mine: false } };
  const offered = (one: SentRequest) => facts([one]).includes("Take back");

  expect([
    offered(request),
    offered({ ...request, state: "in_progress" }),
    offered(theirs),
    offered(accepted),
    offered({ ...request, state: "declined" }),
  ]).toEqual([true, true, false, false, false]);
});

it("gives the handler alone the actions that the state allows", () => {
  const actions = (one: SentRequest) =>
    text(
      renderToStaticMarkup(
        h(HandlerActions, { client, moduleId: "calendar", request: one, onChanged: nothing }),
      ),
    );
  const has = (said: string) =>
    ["Set in progress", "Accept", "Decline"].map((word) => said.includes(word));

  expect([
    has(actions(request)),
    has(actions(accepted)),
    has(actions({ ...request, state: "declined" })),
    has(text(facts([request]))),
    has(text(facts([request], true))),
  ]).toEqual([
    [true, true, true],
    [false, true, true],
    [false, false, false],
    [false, false, false],
    [true, true, true],
  ]);
});

it("starts Accept from the new suggestion, else from the first one, gathering kept", () => {
  const offered = {
    ...request,
    details: { ...request.details!, offer: { date: "2098-10-01", from: "17:00" } },
  };
  const untimed = {
    ...request,
    details: { ...request.details!, suggestions: [{ date: "2098-09-09" }] },
  };

  expect([request, offered, untimed, accepted].map(acceptedStart)).toEqual([
    { date: "2098-09-08", time: "10:30" },
    { date: "2098-10-01", time: "17:30" },
    { date: "2098-09-09", time: "10:00" },
    { date: "2098-09-20", time: "18:00" },
  ]);
  const form = renderToStaticMarkup(
    h(AcceptForm, {
      client,
      moduleId: "calendar",
      request: offered,
      onDone: nothing,
      onCancel: nothing,
    }),
  );
  expect(form).toContain('value="2098-10-01"');
});

it("takes a request back, and tells whether the handler got mail", async () => {
  const calls: string[] = [];
  const server = {
    postModule: async (_module: string, path: string) => {
      calls.push(path);
      return { mailed: false };
    },
  } as unknown as TilePageProps["client"];

  expect([await takeBack(server, "calendar", 4), calls]).toEqual([
    false,
    ["/games/requests/4/take-back"],
  ]);
});

it("asks for the games with a request, from the box and from the mail's link", () => {
  const path = eventsPath(
    "/games",
    "2098-09-01",
    { earlier: false, offset: 0 },
    { ...noFilter, requests: true },
  );
  const picks = (showRequests: boolean) =>
    text(
      renderToStaticMarkup(
        h(SchedulePicks, { filter: noFilter, coaches: [], showRequests, onChange: nothing }),
      ),
    ).includes("Requests");

  expect([
    path.includes("requests=true"),
    requestsAsked("?requests=true"),
    requestsAsked(""),
    picks(true),
    picks(false),
  ]).toEqual([true, true, false, true, false]);
});

it("says that a game with an open request stops a draft", () => {
  const html = renderToStaticMarkup(
    h(BlockedDrafts, {
      blocked: [{ id: 4, game, why: "request_open", verdicts: [] }],
      onRemove: nothing,
    }),
  );

  expect(text(html)).toContain("already has an open request");
});

it("is in Swedish where that is the language", () => {
  setLanguage("sv");

  expect(text(facts([request]))).toContain("Ta tillbaka");
});
