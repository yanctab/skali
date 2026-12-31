import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { CalendarViews } from "../../../tiles/calendar/frontend/src/CalendarViews";
import { EventFacts } from "../../../tiles/calendar/frontend/src/EventDetails";
import type { CalendarEvent } from "../../../tiles/calendar/frontend/src/schedule";

const tagged: CalendarEvent = {
  id: 1,
  origin: "svenskalag",
  kind: "event",
  status: "scheduled",
  team: "P13",
  home: "Example P13",
  away: "North IF",
  series: null,
  maybe_game: true,
  title: "Example P13 - North IF",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-01T19:30:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "",
};
const changes = { onAdd() {}, onEdit() {}, onDelete() {}, async onMark() {} };

afterEach(() => setLanguage("en"));

const facts = (may: boolean) =>
  renderToStaticMarkup(
    h(EventFacts, { event: tagged, description: "", changes: may ? changes : undefined }),
  );

const view = (view: "list" | "day", may: boolean) =>
  renderToStaticMarkup(
    h(CalendarViews, {
      view,
      date: "2098-09-01",
      events: [tagged],
      changes: may ? changes : undefined,
      onOpen() {},
      onView() {},
      onDate() {},
    }),
  );

const marking = (html: string) =>
  ["May be a game", ">Mark as game<", ">Not a game<"].map((text) => html.includes(text));

it("shows the tag and the two answers to those who may change the calendar", () => {
  expect([marking(facts(true)), marking(facts(false))]).toEqual([
    [true, true, true],
    [false, false, false],
  ]);
});

it("shows the tag on the event in the list and in a day, to those who may mark it", () => {
  const has = (html: string) => html.includes("May be a game");
  expect(
    [view("list", true), view("day", true), view("list", false), view("day", false)].map(has),
  ).toEqual([true, true, false, false]);
});

it("is not shown as a game before it is marked one", () => {
  const html = facts(false) + view("list", false);
  expect([html.includes("Home team"), html.includes("Example P13 – North IF")]).toEqual([
    false,
    false,
  ]);
});

it("says what marking it a game makes of it", () => {
  expect(facts(true)).toContain("Example P13 at home against North IF");
});

it("is written in Swedish where that is chosen", () => {
  setLanguage("sv");
  const html = facts(true);
  expect(
    ["Kan vara match", ">Markera som match<", ">Inte en match<"].map((text) => html.includes(text)),
  ).toEqual([true, true, true]);
});

const marked = (kind: "cup" | "event", may: boolean) =>
  renderToStaticMarkup(
    h(EventFacts, {
      event: { ...tagged, kind, maybe_game: undefined, marked: true },
      description: "",
      changes: may ? changes : undefined,
    }),
  );

const takingBack = (html: string) => html.includes(">Take back the mark<");

it("offers to take a mark back on a marked event only, to those who may change", () => {
  const never = renderToStaticMarkup(
    h(EventFacts, {
      event: { ...tagged, maybe_game: undefined },
      description: "",
      changes,
    }),
  );
  expect(
    [marked("cup", true), marked("event", true), never, facts(true), marked("cup", false)].map(
      takingBack,
    ),
  ).toEqual([true, true, false, false, false]);
});
