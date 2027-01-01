import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { sendToCoaches, type SentRequest } from "../../../tiles/calendar/frontend/src/requests";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";
import { CoachesOutcome, CoachesPicks } from "../../../tiles/calendar/frontend/src/SendToCoaches";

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
  state: "in_progress",
  agreed_at: null,
  to_send: true,
};
const text = (html: string) => html.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ");
const nothing = () => {};

it("offers a tick for each game answered since it was last sent, and no other", () => {
  const requests: SentRequest[] = [
    request,
    { ...request, id: 5, game: { ...game, team: "P12" }, to_send: false },
  ];

  const html = renderToStaticMarkup(
    h(CoachesPicks, { requests, ticked: new Set<number>(), onTick: nothing }),
  );

  expect([html.match(/type="checkbox"/g)?.length, text(html)]).toEqual([
    1,
    expect.stringContaining("F11: Club F11 – North IF"),
  ]);
});

it("lists who got no mail, and why", () => {
  const done = {
    mailed: 2,
    without_mail: [
      { name: "Alex Lind", why: "no_address" as const },
      { name: "Bo Berg", why: "no_user" as const },
    ],
  };

  const shown = text(renderToStaticMarkup(h(CoachesOutcome, { done })));

  expect(shown).toContain("Mail sent to 2 people.");
  expect(shown).toContain("Alex Lind: no email address");
  expect(shown).toContain("Bo Berg: no user");
});

it("says how to send again where a mail failed", () => {
  const done = { mailed: 0, without_mail: [{ name: "Alex Lind", why: "failed" as const }] };

  const shown = text(renderToStaticMarkup(h(CoachesOutcome, { done })));

  expect(shown).toContain("press Send to coaches again");
});

it("sends the ticked requests", async () => {
  const posted: unknown[] = [];
  const client = {
    postModule: async (...call: unknown[]) => {
      posted.push(call);
      return { mailed: 1, without_mail: [] };
    },
  } as unknown as TilePageProps["client"];

  await sendToCoaches(client, "calendar", [4, 6]);

  expect(posted).toEqual([["calendar", "/games/requests/send-to-coaches", { requests: [4, 6] }]]);
});
