import {
  capitalised,
  inWords,
  isoDay,
  type ClashKind,
  type TeamColour,
  type TilePageProps,
} from "@skali/kit";
import { calendarTexts } from "./texts";
import { clashesPath, noFilter, readLinked, type Filter } from "./query";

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
  /** Tagged "may be a game": the title has two sides and nobody has said. */
  maybe_game?: boolean;
  /** A user has said whether it is a game, which can be taken back. */
  marked?: boolean;
  title: string;
  // Local times of the club's timezone, as `2027-08-16T10:00:00+02:00`: they
  // are shown as written, not in the reader's timezone
  starts_at: string;
  ends_at: string;
  all_day: boolean;
  gathers_at: string;
  venue: string;
  /** On an outline at a new time: the game it stands for, still at its old one. */
  moved?: CalendarEvent;
}

/** One clash of a game. */
export interface Clash {
  /** The other game's id. */
  with: number;
  mark: ClashKind;
  /** The coaches the two games share; none for a visitor. */
  coaches: string[];
  /** Set for a coach of one of the two teams, of a Clash or a Tight. */
  may_set_aside?: boolean;
}

/** A pair of games that would clash, had it not been set aside. */
export interface SetAside {
  games: [CalendarEvent, CalendarEvent];
  mark: ClashKind;
  /** Who set it aside; not told to a visitor. */
  by?: string;
  at: string;
  /** Set for who set it aside and for an admin of the calendar. */
  may_undo?: boolean;
}

/** A coming game that clashes, with the worst of its clashes as its mark. */
export interface ClashingGame extends CalendarEvent {
  clash: ClashKind;
  clashes: Clash[];
}

/** What `GET /games/clashes` answers. */
export interface Clashes {
  /** The earliest first. */
  games: ClashingGame[];
  /** Each team's coaches, by its name; none for a visitor. */
  coaches: Partial<Record<string, string[]>>;
  /** The coming games of what is picked, and those of them that clash. */
  count: { games: number; clashing: number };
  /** Where two or more coaches are picked. */
  group?: Group;
  /** The earliest first. */
  set_aside?: SetAside[];
}

/** Why a free coach is not given a game beside those that they are given. */
export type Why = "time" | "hall_limit" | "tight" | "team_halls";

/** A game that needs one of the picked coaches. */
export interface GroupGame extends CalendarEvent {
  free: string[];
  /** Who cannot, each with their game that is in the way. */
  busy: { coach: string; game: CalendarEvent; hall: boolean }[];
  /** Who is free, but not given this game, each with the one they are given. */
  taken: { coach: string; game: CalendarEvent; why: Why }[];
  suggested: string | null;
  no_coach: boolean;
}

export interface Group {
  /** The earliest first. */
  games: GroupGame[];
}

export const readClashes = (
  client: TilePageProps["client"],
  moduleId: string,
  filter: Filter = noFilter,
) => readLinked<Clashes>(client, moduleId, clashesPath(filter), filter.links);

/** Each clashing game's mark, by its id. */
export type ClashMarks = Partial<Record<number, ClashKind>>;

export const clashMarks = (clashes: Clashes): ClashMarks =>
  Object.fromEntries([
    ...clashes.games.map(({ id, clash }) => [id, clash]),
    // The worst mark there is, so it takes the place of a clash's
    ...(clashes.group?.games ?? []).filter((game) => game.no_coach).map(noCoach),
  ]);

const noCoach = ({ id }: GroupGame) => [id, "no-coach"] as const;

/** A line about some games, by their ids. */
export type GameNotes = Partial<Record<number, string>>;

/** The coach suggested for each game of a group that has one. */
export const suggestions = (clashes: Clashes): GameNotes =>
  Object.fromEntries(
    (clashes.group?.games ?? []).flatMap(({ id, suggested }) =>
      suggested ? [[id, calendarTexts.suggestedCoach(suggested)]] : [],
    ),
  );

/**
 * What a game is called by: its two sides, where both are told. An event that
 * may be one keeps its title until somebody says it is.
 */
export const gameTitle = (event: Pick<CalendarEvent, "home" | "away" | "title" | "maybe_game">) => {
  const { home, away, title, maybe_game } = event;
  return home && away && !maybe_game ? `${home} – ${away}` : title;
};

export const day = (time: string) => time.slice(0, 10);
export const clock = (time: string) => time.slice(11, 16);

export const kinds: readonly CalendarEvent["kind"][] = ["match", "cup", "practice", "event"];

export const kindName = (kind: CalendarEvent["kind"]) =>
  ({
    match: calendarTexts.kindMatch,
    cup: calendarTexts.kindCup,
    practice: calendarTexts.kindPractice,
    event: calendarTexts.kindEvent,
  })[kind];

/** Each team's colour, by its name; club events have no team, and none. */
export type TeamColours = Partial<Record<string, TeamColour>>;

/**
 * Today in the calendar's timezone, as `2027-08-16`. Where the reader is, when
 * no zone is told or the browser does not know it.
 */
export function today(timezone?: string): string {
  try {
    return isoDay(new Date(), timezone);
  } catch {
    return isoDay(new Date());
  }
}

/** A day as running text writes it: in Swedish, without a capital letter. */
export function dayInText(date: string): string {
  const words = inWords(date, {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: date.slice(0, 4) === today().slice(0, 4) ? undefined : "numeric",
  });
  // A year brings a comma with it: left out, so that all headings read alike
  return words.replace(",", "");
}

/** A day in words, such as `Saturday 16 August`, with the year when it is not this one. */
export function dayName(date: string): string {
  return capitalised(dayInText(date));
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
