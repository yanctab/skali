import type { GridEvent } from "@skali/kit";

/** An event as `GET /events` answers it. */
export interface CalendarEvent {
  id: number;
  origin: "svenskalag" | "manual";
  kind: "match" | "cup" | "practice" | "event";
  status: "scheduled" | "cancelled";
  /** Empty for a club event. */
  team: string;
  home: string | null;
  away: string | null;
  series: string | null;
  title: string;
  // Local times of the club's timezone, as `2027-08-16T10:00:00+02:00`: they
  // are shown as written, not in the reader's timezone
  starts_at: string;
  ends_at: string;
  all_day: boolean;
  gathers_at: string;
  venue: string;
}

export const day = (time: string) => time.slice(0, 10);
export const clock = (time: string) => time.slice(11, 16);

export const kindNames: Record<CalendarEvent["kind"], string> = {
  match: "Match",
  cup: "Cup",
  practice: "Practice",
  event: "Event",
};

/** One colour to each kind, wherever events are shown. */
export const kindTones: Record<CalendarEvent["kind"], GridEvent["tone"]> = {
  match: "primary",
  cup: "secondary",
  practice: "neutral",
  event: "accent",
};

/**
 * Today in the calendar's timezone, as `2027-08-16`. Where the reader is, when
 * no zone is told or the browser does not know it.
 */
export function today(timezone?: string): string {
  // The Swedish way of writing a date is the ISO one
  const date = (timeZone?: string) => new Date().toLocaleDateString("sv-SE", { timeZone });
  try {
    return date(timezone);
  } catch {
    return date();
  }
}

/** A day in words, such as `Saturday 16 August`, with the year when it is not this one. */
export function dayName(date: string): string {
  const words = new Intl.DateTimeFormat("en-GB", {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: date.slice(0, 4) === today().slice(0, 4) ? undefined : "numeric",
    timeZone: "UTC",
  }).format(new Date(`${date}T00:00:00Z`));
  // A year brings a comma with it: left out, so that all headings read alike
  return words.replace(",", "");
}

/** The events under the day each starts on; they come in time order. */
export function byDay(events: CalendarEvent[]): [string, CalendarEvent[]][] {
  const days = new Map<string, CalendarEvent[]>();
  for (const event of events) {
    const date = day(event.starts_at);
    days.set(date, [...(days.get(date) ?? []), event]);
  }
  return [...days];
}
