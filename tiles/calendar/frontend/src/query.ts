import { calendarTexts } from "./texts";
import type { CalendarEvent } from "./schedule";

/** How many events a page holds. */
const PAGE = 50;

/** Where a page of the list is: forward from where it starts, or back before it. */
export interface PageAt {
  earlier: boolean;
  /** How many events of that direction are already shown. */
  offset: number;
}

/** What a page lists, and the name its route answers the list under. */
export type Noun = "events" | "games";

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

/**
 * The filter without what is no longer there to pick: a team or a season that
 * was saved and is gone. A list that could not be read drops nothing.
 */
export function stillThere(
  filter: Filter,
  teams: string[] | null,
  seasons: Season[] | null,
): Filter {
  const gone = seasons !== null && !seasons.some(({ name }) => name === filter.season);
  return {
    ...filter,
    teams: teams ? filter.teams.filter((team) => teams.includes(team)) : filter.teams,
    season: gone ? "" : filter.season,
  };
}

/** What of a page says where its teams are picked. */
interface TeamsOfPage {
  teamPicker?: boolean;
  needsTeam?: boolean;
}

/**
 * What the closed filters are headed with: how many of them narrow the list.
 * Teams picked at the top of the page are not counted.
 */
export function filtersLabel(filter: Filter, page: TeamsOfPage): string {
  const count = filterCount(filter, page);
  return calendarTexts.filters(count);
}

/** What a list without events says, of the filter it was read with. */
export function emptyText(noun: Noun, filter: Filter, page: TeamsOfPage): string {
  const games = noun === "games";
  // Picking teams is not what leaves it empty: they have nothing planned
  if (filterCount(filter, { ...page, teamPicker: true }) > 0) {
    return games ? calendarTexts.noMatchingGames : calendarTexts.noMatchingEvents;
  }
  if (filter.teams.length > 0) return nothingPlanned(filter.teams.length);
  return games ? calendarTexts.noUpcomingGames : calendarTexts.noUpcomingEvents;
}

/** What a week that is a list says when there is nothing in it. */
export function emptyWeekText(noun: Noun, filter: Filter, page: TeamsOfPage): string {
  const others = filterCount(filter, { ...page, teamPicker: true });
  if (filter.teams.length > 0 && others === 0) return nothingPlanned(filter.teams.length);
  return noun === "games" ? calendarTexts.noGamesThisWeek : calendarTexts.noEventsThisWeek;
}

/** What is said when the picked teams, one or more, have nothing. */
export const nothingPlanned = (teams: number) => calendarTexts.nothingPlanned(teams);

/** What a view shows, for `onlyClubEvents`. */
export interface ShownEvents {
  events: CalendarEvent[];
  /** Those from today on: what is planned. All of a period's. */
  ahead: CalendarEvent[];
  /** Whether more of the list is ahead, not read yet. */
  more: boolean;
}

/**
 * Whether teams are picked and only club events are planned: then the teams
 * themselves have nothing, which the club events would hide. Never while more
 * is ahead, or while another filter may hide the teams' events.
 */
export function onlyClubEvents(filter: Filter, { events, ahead, more }: ShownEvents): boolean {
  const others =
    filter.season !== "" || filter.kinds.length > 0 || filter.origins.length > 0 || !filter.club;
  return (
    filter.teams.length > 0 &&
    !others &&
    !more &&
    events.length > 0 &&
    ahead.every(({ team }) => team === "")
  );
}

/** Each filter counts once when something is chosen; club events when left out. */
function filterCount(
  { teams, season, kinds, origins, club }: Filter,
  { teamPicker, needsTeam }: TeamsOfPage,
): number {
  const chosen = [
    !teamPicker && !needsTeam && teams.length > 0,
    season,
    kinds.length > 0,
    origins.length > 0,
    !club,
  ];
  return chosen.filter(Boolean).length;
}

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

/** The path that reads a page of events from a tile's `list` route. */
export function eventsPath(
  list: string,
  start: string,
  { earlier, offset }: PageAt,
  filter: Filter = noFilter,
): string {
  const query = new URLSearchParams({
    [earlier ? "before" : "from"]: start,
    limit: String(PAGE),
    offset: String(offset),
  });
  return filtered(list, query, filter);
}

/** The path that reads everything from one day to another, both included. */
export function periodPath(
  list: string,
  { from, to }: { from: string; to: string },
  filter: Filter = noFilter,
): string {
  return filtered(list, new URLSearchParams({ from, to }), filter);
}

/** A list's path with what the filter says added to the query. */
function filtered(
  list: string,
  query: URLSearchParams,
  { teams, season, kinds, origins, club }: Filter,
): string {
  for (const team of teams) query.append("team", team);
  if (season) query.append("season", season);
  for (const kind of kinds) query.append("kind", kind);
  // There are two origins: both picked is as neither
  if (origins.length === 1) query.append("origin", origins[0]!);
  if (!club) query.append("club", "false");
  return `${list}?${query}`;
}
