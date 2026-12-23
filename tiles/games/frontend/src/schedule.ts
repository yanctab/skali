/** A game as `GET /games` answers it, as far as the page shows it. */
export interface Game {
  id: number;
  kind: "match" | "cup";
  status: "scheduled" | "cancelled";
  team: string;
  home: string | null;
  away: string | null;
  series: string | null;
  title: string;
  // Local times of the season's timezone, as `2027-08-16T10:00:00+02:00`:
  // they are shown as written, not in the reader's timezone
  starts_at: string;
  ends_at: string;
  all_day: boolean;
  gathers_at: string;
  venue: string;
}

export const day = (time: string) => time.slice(0, 10);
export const clock = (time: string) => time.slice(11, 16);

/** Today where the reader is, as `2027-08-16`. */
export function today(): string {
  // The Swedish way of writing a date is the ISO one
  return new Date().toLocaleDateString("sv-SE");
}

/** The last day a game is on: one that ends at midnight ended the day before. */
export function lastDay({ starts_at, ends_at }: Game): string {
  const end = new Date(`${day(ends_at)}T00:00:00Z`);
  if (ends_at.slice(11, 19) === "00:00:00") end.setUTCDate(end.getUTCDate() - 1);
  const last = end.toISOString().slice(0, 10);
  return last > day(starts_at) ? last : day(starts_at);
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

/** The games under the day each starts on; they come in time order. */
export function byDay(games: Game[]): [string, Game[]][] {
  const days = new Map<string, Game[]>();
  for (const game of games) {
    const date = day(game.starts_at);
    days.set(date, [...(days.get(date) ?? []), game]);
  }
  // Sorted: seasons in different timezones can mix the days up
  return [...days].sort(([a], [b]) => a.localeCompare(b));
}

/** A date in words, such as `1 July 2027`. */
export function longDate(date: string): string {
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${date}T00:00:00Z`));
}

/** A date briefly, such as `16 Aug`, with the year when it is not this one. */
export function shortDate(date: string): string {
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    year: date.slice(0, 4) === today().slice(0, 4) ? undefined : "numeric",
    timeZone: "UTC",
  }).format(new Date(`${date}T00:00:00Z`));
}
