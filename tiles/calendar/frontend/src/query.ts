import type { CalendarEvent } from "./schedule";

/** How many events a page holds. */
const PAGE = 50;

/** Where a page of the list is: forward from where it starts, or back before it. */
export interface PageAt {
  earlier: boolean;
  /** How many events of that direction are already shown. */
  offset: number;
}

export type Kind = CalendarEvent["kind"];
export type Origin = CalendarEvent["origin"];

/** What is listed. Nothing picked means all there is of it. */
export interface Filter {
  teams: string[];
  /** A season, such as `HT-26`; empty for all. */
  season: string;
  kinds: Kind[];
  origins: Origin[];
  /** Whether club events, those without a team, are listed. */
  club: boolean;
}

export const noFilter: Filter = { teams: [], season: "", kinds: [], origins: [], club: true };

/** A season as `GET /seasons` answers it, as far as it is used here. */
export interface Season {
  name: string;
  starts_on: string;
  ends_on: string;
}

/**
 * The day the list starts, and pages go forward and back from: today, or the
 * first day of a chosen season that is over, so that it is listed at once.
 */
export function startDay(season: string, seasons: Season[], today: string): string {
  const chosen = seasons.find(({ name }) => name === season);
  return chosen && chosen.ends_on < today ? chosen.starts_on : today;
}

/** The path that reads a page of events, under the routes of a tile's `prefix`. */
export function eventsPath(
  prefix: string,
  start: string,
  { earlier, offset }: PageAt,
  { teams, season, kinds, origins, club }: Filter = noFilter,
): string {
  const query = new URLSearchParams({
    [earlier ? "before" : "from"]: start,
    limit: String(PAGE),
    offset: String(offset),
  });
  for (const team of teams) query.append("team", team);
  if (season) query.append("season", season);
  for (const kind of kinds) query.append("kind", kind);
  // There are two origins: both picked is as neither
  if (origins.length === 1) query.append("origin", origins[0]!);
  if (!club) query.append("club", "false");
  return `${prefix}/events?${query}`;
}
