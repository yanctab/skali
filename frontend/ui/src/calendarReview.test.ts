import type { TilePageProps } from "@skali/kit";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import {
  closeRequests,
  keepOpen,
  movedGames,
  requestMarks,
  type SentRequest,
} from "../../../tiles/calendar/frontend/src/requests";
import { CloseQuestion, ReviewRows } from "../../../tiles/calendar/frontend/src/ReviewList";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import { CoachesPicks } from "../../../tiles/calendar/frontend/src/SendToCoaches";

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
const moved: SentRequest = {
  id: 4,
  game,
  games: [7],
  state: "accepted",
  agreed_at: "2098-09-01T10:00:00+02:00",
  review: "moved",
  to_send: true,
};
const gone: SentRequest = {
  ...moved,
  id: 5,
  game: { ...game, id: 8, away: "South BK" },
  games: [8],
  agreed_at: "2098-09-08T10:00:00+02:00",
  review: "gone",
  removed: true,
};
const text = (html: string) => html.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ");
const nothing = () => {};
const rows = (requests: SentRequest[]) =>
  renderToStaticMarkup(
    h(ReviewRows, {
      requests,
      ticked: new Set<number>(),
      onTick: nothing,
      onClose: nothing,
      onKeep: nothing,
      onOpen: nothing,
    }),
  );

it("marks a game that a sync moved or removed as to review", () => {
  expect(requestMarks([moved, gone])).toEqual({
    7: { state: "to-review" },
    8: { state: "to-review" },
  });
});

it("says the new time of a moved game, and that it is the agreed one", () => {
  expect(text(rows([moved]))).toMatch(/Moved to .*1 Sept.* 10:00, the agreed time\./);
});

it("says that a moved game is not at the agreed time", () => {
  const other = { ...moved, agreed_at: "2098-09-08T10:00:00+02:00" };

  expect(text(rows([other]))).toContain("10:00, not the agreed time.");
});

it("strikes through a removed game, and offers no way into it", () => {
  const html = rows([gone]);

  expect([
    text(html).includes("Removed from the calendar."),
    html.includes("line-through"),
  ]).toEqual([true, true]);
  expect(html).not.toMatch(/<button[^>]*>Club F11/);
});

it("offers a tick, Close and Keep open for each request to review", () => {
  const html = rows([moved, gone]);

  expect([
    html.match(/type="checkbox"/g)?.length,
    html.match(/>Close</g)?.length,
    html.match(/>Keep open</g)?.length,
  ]).toEqual([2, 2, 2]);
});

it("offers only Close for a removed game that is kept open", () => {
  const html = rows([{ ...gone, review: undefined }]);

  expect([html.includes('type="checkbox"'), html.includes(">Keep open<")]).toEqual([false, false]);
  expect(html).toContain(">Close<");
});

it("closes the requests and keeps one open", async () => {
  const written: unknown[] = [];
  const client = {
    writeModule: async (...call: unknown[]) => void written.push(call),
  } as unknown as TilePageProps["client"];

  await closeRequests(client, "calendar", [4, 5]);
  await keepOpen(client, "calendar", 4);

  expect(written).toEqual([
    ["calendar", "POST", "/games/requests/close", { requests: [4, 5] }],
    ["calendar", "POST", "/games/requests/4/keep-open", {}],
  ]);
});

it("draws no outline at an agreed time for a removed game", () => {
  expect(movedGames([gone])).toEqual([]);
});

it("offers a game to review in Send to coaches, and says when it is removed", () => {
  const html = renderToStaticMarkup(
    h(CoachesPicks, { requests: [gone], ticked: new Set<number>(), onTick: nothing }),
  );

  expect([
    text(html).includes("removed from the calendar"),
    text(html).includes("To review"),
  ]).toEqual([true, true]);
});

// Close and Close all ticked ask first, as Close request in the game's details does
const question = (requests: SentRequest[], onConfirm = nothing, onCancel = nothing) =>
  CloseQuestion({ requests, onConfirm, onCancel }) as ReactElement<{
    onConfirm: () => void;
    onCancel: () => void;
  }>;

it("asks before Close closes a request, and names its game", () => {
  const html = renderToStaticMarkup(question([moved]));

  expect(text(html)).toContain("Close the request for Club F11 – North IF on");
  expect([...html.matchAll(/<button[^>]*>(.*?)<\/button>/g)].map((b) => text(b[1]).trim())).toEqual(
    ["Cancel", "Close request"],
  );
});

it("asks before Close all ticked closes, and says how many", () => {
  expect(text(renderToStaticMarkup(question([moved, gone])))).toContain(
    "Close the requests for 2 games?",
  );
});

it("closes nothing on Cancel, and the asked requests when confirmed", () => {
  const closed: string[] = [];
  const asked = question(
    [moved, gone],
    () => closed.push("closed"),
    () => closed.push("cancelled"),
  );

  asked.props.onCancel();
  expect(closed).toEqual(["cancelled"]);
  asked.props.onConfirm();
  expect(closed).toEqual(["cancelled", "closed"]);
});
