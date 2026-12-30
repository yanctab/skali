// What the calendar grids, `TimeGrid` and `MonthGrid`, share. A time is a
// local time as written, such as `2027-08-16T10:00:00+02:00`: it is shown as
// it stands, not in the reader's timezone. A day is `2027-08-16`.

import { clashWord, type ClashKind } from "./ClashMark";
import type { TeamColour } from "./ColourDot";
import { dateFormat } from "./format";
import { requestWords, type EventRequest } from "./RequestMark";
import { kitTexts } from "./texts";

/** An event as a calendar grid shows it. */
export interface GridEvent {
  id: number | string;
  title: string;
  /** What else is shown where there is room, such as whose it is. */
  detail?: string;
  startsAt: string;
  endsAt: string;
  allDay: boolean;
  /** The name of the kind of thing it is: events of one kind share a colour. */
  kind: string;
  tone: "primary" | "secondary" | "accent" | "neutral";
  /**
   * The colours don't tell the kinds apart: a day and a week write the kind on
   * the event, and a month has no key of kinds.
   */
  writeKind?: boolean;
  /** What is wrong with when it is. */
  clash?: ClashKind;
  /** Where a request about it stands. */
  request?: EventRequest;
  /** Its team's colour, shown as a dot, also in place of the kind's. */
  colour?: TeamColour;
  /** The event is off, such as cancelled. */
  struck?: boolean;
  /** Set on an event that can be opened: it is then a button that calls this. */
  onOpen?: () => void;
}

/** The dots of some events: each team colour once, and each kind without one. */
export const dotsOf = (events: GridEvent[]) => [
  ...new Map(events.map(({ kind, tone, colour }) => [colour ?? kind, { tone, colour }])),
];

/** The colours of a kind: the faint fill of an event, its edge and its dot. */
export const tones = {
  primary: { fill: "bg-primary-tint", edge: "border-primary", dot: "bg-primary" },
  secondary: { fill: "bg-secondary-tint", edge: "border-secondary", dot: "bg-secondary" },
  accent: { fill: "bg-accent-tint", edge: "border-accent", dot: "bg-accent" },
  neutral: { fill: "bg-border/70", edge: "border-muted", dot: "bg-muted" },
};

export const dayOf = (time: string) => time.slice(0, 10);
export const clockOf = (time: string) => time.slice(11, 16);

/** The last day an event is on: one that ends at midnight ended the day before. */
export function lastDay(startsAt: string, endsAt: string): string {
  const end = new Date(`${dayOf(endsAt)}T00:00:00Z`);
  if (endsAt.slice(11, 19) === "00:00:00") end.setUTCDate(end.getUTCDate() - 1);
  const last = end.toISOString().slice(0, 10);
  return last > dayOf(startsAt) ? last : dayOf(startsAt);
}

/** The kinds of clash, the worst first. */
const worstFirst: ClashKind[] = ["no-coach", "clash", "tight", "same-cup", "not-final"];

/** The marks of some events, each once: clashes the worst first, then requests. */
export function marksOf(events: GridEvent[]) {
  const clashes = worstFirst.filter((kind) => events.some((event) => event.clash === kind));
  const requests = [
    ...new Map(
      events.flatMap(({ request }) => (request ? [[requestWords(request), request]] : [])),
    ).values(),
  ];
  return { clashes, requests, words: [...clashes.map(clashWord), ...requests.map(requestWords)] };
}

/** What is said of an event, on one line; `time` is empty for none. */
export const inOneLine = (time: string, event: GridEvent) =>
  [
    time,
    event.title,
    event.detail,
    event.kind,
    event.struck && kitTexts.cancelled,
    ...marksOf([event]).words,
  ]
    .filter(Boolean)
    .join(", ");

/** A day with its weekday and month, such as in the name of a button. */
export const longDay = (day: string) =>
  inWords(day, { weekday: "long", day: "numeric", month: "long" }).replace(",", "");

/** The name of the button that opens an event, on the day it is tapped. */
export const openName = (time: string, event: GridEvent, day: string) =>
  kitTexts.openEvent(inOneLine(time, event), longDay(day));

/** A day written as the options say. */
export function inWords(date: string, options: Intl.DateTimeFormatOptions): string {
  return dateFormat({ ...options, timeZone: "UTC" }).format(new Date(`${date}T00:00:00Z`));
}

/** The day that many days after a day, or before it when negative. */
export function addDays(date: string, days: number): string {
  const day = new Date(`${date}T00:00:00Z`);
  day.setUTCDate(day.getUTCDate() + days);
  return day.toISOString().slice(0, 10);
}

/** The Monday of a day's week. */
export function monday(date: string): string {
  return addDays(date, -((new Date(`${date}T00:00:00Z`).getUTCDay() + 6) % 7));
}

/** The days of the whole weeks, Monday to Sunday, of a month such as `2027-08`. */
export function monthDays(month: string): string[] {
  const days: string[] = [];
  for (let day = monday(`${month}-01`); ; day = addDays(day, 7)) {
    if (day.slice(0, 7) > month) return days;
    for (let index = 0; index < 7; index++) days.push(addDays(day, index));
  }
}
