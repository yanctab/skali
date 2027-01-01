import type { TilePageProps } from "@skali/kit";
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
  /** The coaches picked on the game schedule, listed with the picked teams. */
  coaches: string[];
  /** A season, such as `HT-26`; empty for all. */
  season: string;
  kinds: Kind[];
  origins: Origin[];
  /** Whether club events, those without a team, are listed. */
  club: boolean;
  /** The boxes of the game schedule: any ticked one lists what matches it. */
  clashes: boolean;
  otherHalls: boolean;
  /** The reader's own links on the game schedule, which narrow nothing. */
  links: OwnLink[];
  /** The box of the games with a request. */
  requests?: boolean;
  /** Only for two or more picked coaches; it is not saved. */
  noCoach?: boolean;
}

/** "I also play in this team": a coach, by name, and a team. */
export interface OwnLink {
  coach: string;
  team: string;
}

export const noFilter: Filter = {
  teams: [],
  coaches: [],
  season: "",
  kinds: [],
  origins: [],
  club: true,
  clashes: false,
  otherHalls: false,
  links: [],
};

/** The list with Clashes ticked, which the Clashes button opens. */
export const clashesList = (filter: Filter) => ({
  view: "list" as const,
  filter: { ...filter, clashes: true },
});

/** A coach as `GET /games/coaches` answers one. */
export interface Coach {
  name: string;
  teams: string[];
}

/**
 * The teams of what is picked: those picked, and those of the picked coaches.
 * None is every team.
 */
export function pickedTeams(filter: Filter, coaches: Coach[]): string[] {
  const coached = coaches.filter(({ name }) => filter.coaches.includes(name));
  return [...new Set([...filter.teams, ...coached.flatMap(({ teams }) => teams)])];
}

/**
 * The filter without what is no longer there to pick: a team, a season or a
 * coach that was saved and is gone. A list that could not be read drops nothing.
 */
export function stillThere(
  filter: Filter,
  teams: string[] | null,
  seasons: Season[] | null,
  coaches: Coach[] | null = null,
): Filter {
  const gone = seasons !== null && !seasons.some(({ name }) => name === filter.season);
  return {
    ...filter,
    teams: teams ? filter.teams.filter((team) => teams.includes(team)) : filter.teams,
    season: gone ? "" : filter.season,
    coaches: coaches
      ? filter.coaches.filter((picked) => coaches.some(({ name }) => name === picked))
      : filter.coaches,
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
  if (pickedAbove(filter) || filterCount(filter, { ...page, teamPicker: true }) > 0) {
    return games ? calendarTexts.noMatchingGames : calendarTexts.noMatchingEvents;
  }
  if (filter.teams.length > 0) return nothingPlanned(filter.teams.length);
  return games ? calendarTexts.noUpcomingGames : calendarTexts.noUpcomingEvents;
}

/** What a week that is a list says when there is nothing in it. */
export function emptyWeekText(noun: Noun, filter: Filter, page: TeamsOfPage): string {
  const others = pickedAbove(filter) || filterCount(filter, { ...page, teamPicker: true }) > 0;
  if (filter.teams.length > 0 && !others) return nothingPlanned(filter.teams.length);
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

/** Two or more picked coaches share the games between them. */
export const isGroup = ({ coaches }: Filter) => coaches.length > 1;

const narrowsToNoCoach = (filter: Filter) => filter.noCoach === true && isGroup(filter);

/** Whether what the game schedule keeps in view narrows the list. */
const pickedAbove = ({ coaches, clashes, otherHalls, requests }: Filter) =>
  coaches.length > 0 || clashes || otherHalls || requests === true;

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

/** The path that reads which games clash and how many there are: the boxes narrow the list only. */
export function clashesPath(filter: Filter): string {
  const asked = asQuery(new URLSearchParams(), filter).toString();
  return asked ? `/games/clashes?${asked}` : "/games/clashes";
}

/** A list's path with what the filter says added to the query. */
function filtered(list: string, query: URLSearchParams, filter: Filter): string {
  asQuery(query, filter);
  if (filter.clashes) query.append("clashes", "true");
  if (filter.otherHalls) query.append("other_halls", "true");
  if (narrowsToNoCoach(filter)) query.append("no_coach", "true");
  if (filter.requests) query.append("requests", "true");
  return `${list}?${query}`;
}

/**
 * Reads a list by its path, with the reader's own links. They go in the body of
 * a `POST`, so that the names a visitor typed are in no address, and so in no
 * access log. A logged-in reader's are passed over for those on the server.
 */
export function readLinked<T>(
  client: TilePageProps["client"],
  moduleId: string,
  path: string,
  links: OwnLink[],
): Promise<T> {
  return links.length > 0
    ? client.postModule<T>(moduleId, path, { links })
    : client.readModule<T>(moduleId, path);
}

/** Adds what the filter says, but for the boxes and the links. */
function asQuery(
  query: URLSearchParams,
  { teams, coaches, season, kinds, origins, club }: Filter,
): URLSearchParams {
  for (const team of teams) query.append("team", team);
  for (const coach of coaches) query.append("coach", coach);
  if (season) query.append("season", season);
  for (const kind of kinds) query.append("kind", kind);
  // There are two origins: both picked is as neither
  if (origins.length === 1) query.append("origin", origins[0]!);
  if (!club) query.append("club", "false");
  return query;
}
