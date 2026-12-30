import { Badge } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { EventList } from "../../../tiles/calendar/frontend/src/EventList";
import { eventsPath } from "../../../tiles/calendar/frontend/src/query";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";

const practice: CalendarEvent = {
  id: 1,
  origin: "svenskalag",
  kind: "practice",
  status: "scheduled",
  team: "P12",
  home: null,
  away: null,
  series: null,
  title: "Träning",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:30:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "North Hall",
};

const list = (...events: CalendarEvent[]) =>
  renderToStaticMarkup(
    h(EventList, { events, more: false, earlier: true, onEarlier() {}, onMore() {} }),
  )
    // A colon in a row's lead has a span of its own and is read with its time
    .replaceAll('<span class="normal-nums">:</span>', ":");

it("groups the events by day, each row led by its time", () => {
  const html = list(practice, { ...practice, id: 2, starts_at: "2098-09-02T09:15:00+02:00" });
  const order = ["Monday 1 September", "18:00", "Tuesday 2 September", "09:15"].map((text) =>
    html.indexOf(text),
  );
  expect(order.every((at, index) => at > (order[index - 1] ?? -1))).toBe(true);
});

it("marks the kind and the team of an event", () => {
  const html = list(practice);
  expect([html.includes(">Practice<"), html.includes(">P12<")]).toEqual([true, true]);
});

it("marks each kind with its word, in the same quiet tone", () => {
  const names = { match: "Match", cup: "Cup", practice: "Practice", event: "Event" };
  const kinds = ["match", "cup", "practice", "event"] as const;
  const wrong = kinds.filter((kind) => {
    const badge = h(Badge, { children: names[kind] });
    return !list({ ...practice, kind }).includes(renderToStaticMarkup(badge));
  });
  expect(wrong).toEqual([]);
});

it("marks an event added in skali, and no other", () => {
  const imported = list(practice);
  const manual = list({ ...practice, origin: "manual" });
  expect([imported.includes("Added in skali"), manual.includes("Added in skali")]).toEqual([
    false,
    true,
  ]);
});

it("strikes through and marks a cancelled event", () => {
  const html = list({ ...practice, status: "cancelled" });
  expect([html.includes("line-through"), html.includes(">Cancelled<")]).toEqual([true, true]);
});

it("has an Earlier link, and offers later events while there are more", () => {
  const props = { events: [practice], onEarlier() {}, onMore() {} };
  const show = (earlier: boolean, more: boolean) =>
    renderToStaticMarkup(h(EventList, { ...props, earlier, more }));
  expect(
    [show(true, true), show(false, false)].map((html) => [
      html.includes("Earlier"),
      html.includes("Show later events"),
    ]),
  ).toEqual([
    [true, true],
    [false, false],
  ]);
});

it("loads forward from today in pages, and back before it", () => {
  const today = "2098-09-01";
  expect([
    eventsPath("/events", today, { earlier: false, offset: 0 }),
    eventsPath("/events", today, { earlier: false, offset: 50 }),
    eventsPath("/events", today, { earlier: true, offset: 0 }),
  ]).toEqual([
    "/events?from=2098-09-01&limit=50&offset=0",
    "/events?from=2098-09-01&limit=50&offset=50",
    "/events?before=2098-09-01&limit=50&offset=0",
  ]);
});
