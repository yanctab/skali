import { addDays, capitalised, inWords, monday, monthDays } from "@skali/kit";
import { dayInText, dayName } from "./schedule";
import { calendarTexts } from "./texts";

export const views = ["list", "day", "week", "month"] as const;
export type View = (typeof views)[number];
/** A view of one period of time; the list runs on. */
export type PeriodView = Exclude<View, "list">;

export const viewName = (view: View) =>
  ({
    list: calendarTexts.viewList,
    day: calendarTexts.day,
    week: calendarTexts.viewWeek,
    month: calendarTexts.viewMonth,
  })[view];

export interface Period {
  /** The first and last day that is read, both included. */
  from: string;
  to: string;
  /** What the period is called. */
  title: string;
}

/** The days a view shows around a date. */
export function period(view: PeriodView, date: string): Period {
  if (view === "day") return { from: date, to: date, title: dayName(date) };
  if (view === "month") {
    // The grid's whole weeks, so that the days around the month have their events
    const days = monthDays(date.slice(0, 7));
    return { from: days[0]!, to: days[days.length - 1]!, title: monthName(date) };
  }
  const from = monday(date);
  const to = addDays(from, 6);
  return { from, to, title: `${dayName(from)} – ${dayInText(to)}` };
}

/** The date a day, a week or a month before or after a date. */
export function step(view: PeriodView, date: string, by: 1 | -1): string {
  if (view !== "month") return addDays(date, view === "week" ? by * 7 : by);
  const [year, month, day] = date.split("-").map(Number) as [number, number, number];
  // Day 0 of the month after is the last day of the month
  const last = new Date(Date.UTC(year, month + by, 0));
  last.setUTCDate(Math.min(day, last.getUTCDate()));
  return last.toISOString().slice(0, 10);
}

function monthName(date: string): string {
  return capitalised(inWords(date, { month: "long", year: "numeric" }));
}
