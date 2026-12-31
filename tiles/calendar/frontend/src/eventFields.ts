import { ApiError } from "@skali/client";
import { addDays, type TilePageProps } from "@skali/kit";
import type { Preset } from "./CalendarPage";
import type { Filter, Kind } from "./query";
import { day, type CalendarEvent } from "./schedule";
import { calendarTexts } from "./texts";
import type { View } from "./view";

/** What those who may change events can do from a view. */
export interface Changes {
  /** Adds one on a day, at a time when an hour was picked. */
  onAdd: (day: string, time?: string) => void;
  onEdit: (event: CalendarEvent) => void;
  onDelete: (event: CalendarEvent) => void;
  /** Says whether an event tagged "may be a game" is one. Settles when done. */
  onMark: (event: CalendarEvent, game: boolean | null) => Promise<void>;
  /** The events being deleted, by id: their Delete waits. */
  removing?: ReadonlySet<number>;
}

/** An event as `GET /events/{id}` answers it. */
export interface WrittenEvent extends CalendarEvent {
  description: string;
  /** The title as written: empty for a game that is called by its teams. */
  own_title: string;
}

/** The event as the form shows it. Times are local times of the club. */
export interface EventFields {
  kind: Kind;
  title: string;
  /** As `2027-08-16T18:00`. */
  startsAt: string;
  endsAt: string;
  team: string;
  venue: string;
  description: string;
  home: string;
  away: string;
  series: string;
  /** A time of day, as `17:15`; empty for the start. */
  gathering: string;
  /** The day of the gathering when it is not that of the start, else empty. */
  gatheredOn: string;
}

export const isGame = (kind: Kind) => kind === "match" || kind === "cup";

/** Whether it can do without a title: a game with both its teams is called by them. */
export const calledByTeams = ({ kind, home, away }: EventFields) =>
  isGame(kind) && home.trim() !== "" && away.trim() !== "";

/** The fields the form asks for before a save: a title, or a game's two teams. */
type Asked = "title" | "home" | "away";

/** What the form lacks before it can be saved, in words by each field. */
export function missing(fields: EventFields): Partial<Record<Asked, string>> {
  if (fields.title.trim() !== "" || calledByTeams(fields)) return {};
  if (!isGame(fields.kind)) return { title: calendarTexts.titleMissing };
  return {
    title: calendarTexts.gameTitleMissing,
    ...(fields.home.trim() === "" && { home: calendarTexts.homeMissing }),
    ...(fields.away.trim() === "" && { away: calendarTexts.awayMissing }),
  };
}

/**
 * Whether the reader may change events. The calendar is asked: the panel leaves
 * out a tile without a page, as `calendar-edit` is, for all but an admin.
 */
export async function readMayEdit(
  client: TilePageProps["client"],
  moduleId: string,
  prefix: string,
): Promise<boolean> {
  const path = `${prefix}/may-edit`;
  return (await client.readModule<{ may_edit: boolean }>(moduleId, path)).may_edit;
}

/**
 * The day the add button takes from a view. The list has no day of its own but
 * where it starts; `date` is that of the day, week or month.
 */
export const dayToAdd = (view: View, start: string, date: string) =>
  view === "list" ? start : date;

/** Where a new event starts when no hour was picked. */
const USUAL_TIME = "18:00";

interface From {
  preset: Pick<Preset, "kinds" | "needsTeam">;
  /** The day of the view. */
  date: string;
  /** The hour that was picked in it, when one was. */
  time?: string;
  filter: Filter;
}

/** What a new event starts with, from the view it is added in. */
export function newFields({ preset, date, time = USUAL_TIME, filter }: From): EventFields {
  const only = filter.kinds.length === 1 ? filter.kinds[0] : undefined;
  const hour = Number(time.slice(0, 2)) + 1;
  // An hour long; the last hour of a day ends on the next
  const end = `${hour === 24 ? addDays(date, 1) : date}T${String(hour % 24).padStart(2, "0")}`;
  return {
    kind: only ?? preset.kinds?.[0] ?? "event",
    title: "",
    startsAt: `${date}T${time}`,
    endsAt: `${end}${time.slice(2)}`,
    // The team calendar is about its teams; elsewhere one picked team says whose it is
    team: preset.needsTeam || filter.teams.length === 1 ? (filter.teams[0] ?? "") : "",
    venue: "",
    description: "",
    home: "",
    away: "",
    series: "",
    gathering: "",
    gatheredOn: "",
  };
}

/** A stored event as the form shows it. */
export function fieldsOf(event: WrittenEvent): EventFields {
  // The times are told in the club's timezone: their offset is left out
  const local = (time: string) => time.slice(0, 16);
  const gathers = event.gathers_at !== event.starts_at;
  return {
    kind: event.kind,
    title: event.own_title,
    startsAt: local(event.starts_at),
    endsAt: local(event.ends_at),
    team: event.team,
    venue: event.venue,
    description: event.description,
    home: event.home ?? "",
    away: event.away ?? "",
    series: event.series ?? "",
    gathering: gathers ? event.gathers_at.slice(11, 16) : "",
    gatheredOn:
      gathers && day(event.gathers_at) !== day(event.starts_at) ? day(event.gathers_at) : "",
  };
}

/** What the server is sent: a game's fields only for a match or a cup. */
export function values(fields: EventFields) {
  const { startsAt, endsAt, gathering, gatheredOn, home, away, series, ...rest } = fields;
  const game = isGame(fields.kind);
  return {
    ...rest,
    starts_at: startsAt,
    ends_at: endsAt,
    home: game ? home : null,
    away: game ? away : null,
    series: game ? series : null,
    gathers_at: game && gathering ? `${gatheredOn || day(startsAt)}T${gathering}` : null,
  };
}

/** Whether something in a form differs from what it opened with. */
export const unsaved = (fields: EventFields, opened: EventFields) =>
  (Object.keys(fields) as (keyof EventFields)[]).some((name) => fields[name] !== opened[name]);

/** The fields with another start, and the end as long after it as before. */
export function movedTo(fields: EventFields, startsAt: string): EventFields {
  // Read as UTC, so that no change of the clocks comes in between
  const at = (time: string) => Date.parse(`${time}Z`);
  const end = at(startsAt) + at(fields.endsAt) - at(fields.startsAt);
  const endsAt = Number.isNaN(end) ? fields.endsAt : new Date(end).toISOString().slice(0, 16);
  return { ...fields, startsAt, endsAt };
}

/** Why the server refused a change, by its reason. */
const refusals: Record<string, () => string> = {
  title_empty: () => calendarTexts.titleNeeded,
  time_invalid: () => calendarTexts.timesMissing,
  end_before_start: () => calendarTexts.endBeforeStart,
  event_unknown: () => calendarTexts.eventGone,
  event_imported: () => calendarTexts.eventFromFeed,
  not_tagged: () => calendarTexts.alreadyMarked,
  not_marked: () => calendarTexts.notMarked,
};

export function refusal(error: unknown): string {
  const refused = error instanceof ApiError ? error : null;
  // The grant to edit was taken away: trying again cannot help
  if (refused?.status === 403) return calendarTexts.mayNotChange;
  return refusals[refused?.reason ?? ""]?.() ?? calendarTexts.changeFailed;
}

/** What can take the focus back, such as the button that opened a form. */
type Focusable = { isConnected: boolean; focus(): void };

/**
 * Remembers what had the focus when a form opened, and gives it back when the
 * form closes: else it is lost with the form, and the Tab key starts over at
 * the top. Not when that is gone from the page, such as a deleted event's.
 */
export function focusBack() {
  let from: Focusable | null = null;
  return {
    keep(element: Focusable | null) {
      from = element;
    },
    give() {
      if (from?.isConnected) from.focus();
      from = null;
    },
  };
}
