// What the calendar grids, `TimeGrid` and `MonthGrid`, share. A time is a
// local time as written, such as `2027-08-16T10:00:00+02:00`: it is shown as
// it stands, not in the reader's timezone. A day is `2027-08-16`.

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
  /** The event is off, such as cancelled. */
  struck?: boolean;
}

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

/** A day written as the options say. */
export function inWords(date: string, options: Intl.DateTimeFormatOptions): string {
  return new Intl.DateTimeFormat("en-GB", { ...options, timeZone: "UTC" }).format(
    new Date(`${date}T00:00:00Z`),
  );
}
