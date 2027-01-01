import {
  dayAndTime,
  inWords,
  type ClashKind,
  type EventRequest,
  type TilePageProps,
} from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { clock, day, type CalendarEvent } from "./schedule";

/** A suggested time as the server has it. */
export interface Suggestion {
  date: string;
  from?: string;
  to?: string;
}

/** A suggestion as it is filled in: empty where nothing is written. */
export interface Row {
  date: string;
  from: string;
  to: string;
}

export interface Draft {
  id: number;
  game: CalendarEvent;
  suggestions: Suggestion[];
  comment: string;
}

/** What `GET /games/requests` answers: what the reader may ask for, and their drafts. */
export interface Mine {
  teams: string[];
  /** Set for a handler and an admin, who may ask for any team's game. */
  any: boolean;
  drafts: Draft[];
}

/** A game that fills a suggested time, or comes close to it. */
export type Filling = Pick<
  CalendarEvent,
  "team" | "title" | "home" | "away" | "starts_at" | "all_day"
> & {
  mark: ClashKind;
  /** The time is one a request has asked for, not the game's own. */
  asked: boolean;
  /** The time is one that another of the reader's drafts suggests. */
  drafted?: boolean;
};

export interface Verdict {
  colour: "green" | "orange" | "red";
  games: Filling[];
  too_short: boolean;
}

/** Whether the reader is offered to ask for a new time of a game. The server asks again. */
export function mayAsk(mine: Mine | null, event: CalendarEvent, now: Date): boolean {
  return (
    mine !== null &&
    event.kind === "match" &&
    event.status === "scheduled" &&
    event.team !== "" &&
    new Date(event.ends_at) > now &&
    (mine.any || mine.teams.includes(event.team))
  );
}

/** What keeps a suggestion from being checked; null when nothing does. */
export function rowProblem(
  { date, from, to }: Row,
  today: string,
): "date" | "past" | "from" | "to" | null {
  if (!date) return "date";
  if (date < today) return "past";
  if (to && !from) return "from";
  if (to && to <= from) return "to";
  return null;
}

const written = ({ date, from, to }: Row): Suggestion => ({
  date,
  ...(from && { from }),
  ...(to && { to }),
});

/** Nothing of it is filled in. */
export const blank = ({ date, from, to }: Row) => !date && !from && !to;

/** The verdict of each row that can be checked, in the row's place. */
export async function checkRows(
  client: TilePageProps["client"],
  moduleId: string,
  game: number,
  rows: Row[],
  today: string,
): Promise<(Verdict | undefined)[]> {
  const ready = rows.filter((row) => rowProblem(row, today) === null);
  if (ready.length === 0) return rows.map(() => undefined);
  const { verdicts } = await client.postModule<{ verdicts: Verdict[] }>(
    moduleId,
    "/games/requests/check",
    { game, suggestions: ready.map(written) },
  );
  return rows.map((row) => verdicts[ready.indexOf(row)]);
}

/** Keeps the rows that are filled in as the reader's draft of the game. */
export function saveDraft(
  client: TilePageProps["client"],
  moduleId: string,
  game: number,
  rows: Row[],
  comment: string,
): Promise<void> {
  const suggestions = rows.filter((row) => !blank(row)).map(written);
  const path = `/games/requests/drafts/${game}`;
  return client.writeModule(moduleId, "PUT", path, { suggestions, comment });
}

/** Removes the reader's draft with that id. */
export function removeDraft(
  client: TilePageProps["client"],
  moduleId: string,
  id: number,
): Promise<void> {
  return client.writeModule(moduleId, "DELETE", `/games/requests/${id}`);
}

/** What a logged-in reader of the game schedule may ask for; null to a visitor. */
async function readMine(client: TilePageProps["client"], moduleId: string): Promise<Mine | null> {
  if ((await client.me()) === null) return null;
  return client.readModule<Mine>(moduleId, "/games/requests");
}

/** Reads the reader's requests where `wanted`, and again after each `changed`. */
export function useRequests(
  client: TilePageProps["client"],
  moduleId: string,
  wanted: boolean,
  changed: number,
) {
  const [mine, setMine] = useState<Mine | null>(null);
  const [unread, setUnread] = useState(false);
  const [saved, setSaved] = useState(0);

  useEffect(() => {
    if (!wanted) return;
    let current = true;
    readMine(client, moduleId).then(
      (read) => {
        if (!current) return;
        setMine(read);
        setUnread(false);
      },
      () => {
        if (current) setUnread(true);
      },
    );
    return () => {
      current = false;
    };
  }, [client, moduleId, wanted, changed, saved]);

  return { mine, unread, reload: useCallback(() => setSaved((count) => count + 1), []) };
}

/** What only those who may follow a request see of it. */
export interface RequestDetails {
  mine: boolean;
  requester: string;
  suggestions: Suggestion[];
  comment: string;
  /** The handler's comment. */
  answer: string;
  /** The time the handler suggests instead. */
  offer: Suggestion | null;
}

/** A sent request as `GET /games/requests/sent` answers it. */
export interface SentRequest {
  id: number;
  /** The game, at the time the calendar has it. */
  game: CalendarEvent;
  /** The entries of the game: two of an internal one. */
  games: number[];
  state: "requested" | "in_progress" | "accepted" | "declined";
  agreed_at: string | null;
  /** The calendar no longer has the game: it is as the request has it. */
  removed?: boolean;
  /** Of the handler: answered, or changed, since it was last sent to the coaches. */
  to_send?: boolean;
  /** Of the handler: what a sync did to the game, until they have seen it. */
  review?: "moved" | "gone";
  details?: RequestDetails;
}

export interface Sent {
  requests: SentRequest[];
  /** The reader handles the requests. */
  handles: boolean;
}

export const isOpen = ({ state }: SentRequest) => state === "requested" || state === "in_progress";

/** A day and time as a mark writes it, such as `Sat 20 Sept 18:00`. */
function dayTime(time: string): string {
  const options = { weekday: "short", day: "numeric", month: "short" } as const;
  return dayAndTime(inWords(day(time), options).replace(",", ""), clock(time), " ");
}

/** Whether the game is agreed to another time than the calendar has it at. */
const moves = ({ state, agreed_at, game }: SentRequest) =>
  state === "accepted" &&
  agreed_at !== null &&
  Date.parse(agreed_at) !== Date.parse(game.starts_at);

/** The mark of each game: where its newest request stands. */
export function requestMarks(requests: SentRequest[]): Record<number, EventRequest> {
  const marks: Record<number, EventRequest> = {};
  for (const request of [...requests].sort((a, b) => a.id - b.id)) {
    const state = request.state === "in_progress" ? "in-progress" : request.state;
    const mark: EventRequest = request.review
      ? { state: "to-review" }
      : moves(request)
        ? { state, movesTo: dayTime(request.agreed_at!) }
        : { state };
    for (const game of request.games) marks[game] = mark;
  }
  return marks;
}

/** A time that much later, written in the same offset. */
function later(time: string, by: number): string {
  const offset = time.slice(19);
  const [hours, minutes] = [Number(offset.slice(1, 3)), Number(offset.slice(4, 6))];
  const ahead = (offset.startsWith("-") ? -1 : 1) * (hours * 60 + minutes) * 60_000;
  return new Date(Date.parse(time) + by + ahead).toISOString().slice(0, 19) + offset;
}

const between = (from: string, to: string) => Date.parse(to) - Date.parse(from);

/**
 * An outline at the new time of each accepted game that has not moved yet. Of
 * a game accepted twice the last asked holds. Its id is below zero, so that it
 * is no game's.
 */
export function movedGames(requests: SentRequest[]): CalendarEvent[] {
  const accepted = requests.filter(({ state, removed }) => state === "accepted" && !removed);
  const held = accepted.filter(
    (one) => !accepted.some((other) => other.game.id === one.game.id && other.id > one.id),
  );
  return held.filter(moves).map(({ id, game, agreed_at }) => ({
    ...game,
    id: -id,
    starts_at: agreed_at!,
    ends_at: later(agreed_at!, between(game.starts_at, game.ends_at)),
    gathers_at: later(agreed_at!, -between(game.gathers_at, game.starts_at)),
    moved: game,
  }));
}

/** The events with the outlines of these teams and days among them, in order. */
export function withMoved(
  events: CalendarEvent[],
  outlines: CalendarEvent[],
  { teams, from, to }: { teams: string[]; from: string; to?: string },
): CalendarEvent[] {
  const among = outlines.filter(
    (outline) =>
      (teams.length === 0 || teams.includes(outline.team)) &&
      day(outline.starts_at) >= from &&
      (to === undefined || day(outline.starts_at) <= to),
  );
  return [...events, ...among].sort((a, b) => Date.parse(a.starts_at) - Date.parse(b.starts_at));
}

/** A clock time that many minutes later, on the same day. */
function laterClock(time: string, minutes: number): string {
  const [hours, past] = time.split(":").map(Number) as [number, number];
  const all = Math.min(Math.max(hours * 60 + past + minutes, 0), 24 * 60 - 1);
  return [Math.floor(all / 60), all % 60].map((part) => String(part).padStart(2, "0")).join(":");
}

/**
 * The day and start that Accept starts from: what is agreed, else the handler's
 * new suggestion, else the first of the requester's. A suggestion says when the
 * game gathers.
 */
export function acceptedStart({ game, agreed_at, details }: SentRequest) {
  if (agreed_at) return { date: day(agreed_at), time: clock(agreed_at) };
  const suggestion = details?.offer ?? details?.suggestions[0];
  const gathering = between(game.gathers_at, game.starts_at) / 60_000;
  const from = suggestion?.from ?? clock(game.gathers_at);
  return { date: suggestion?.date ?? day(game.starts_at), time: laterClock(from, gathering) };
}

/** The address that the mail about a request links to asks for the requests. */
export const requestsAsked = (search: string) =>
  new URLSearchParams(search).get("requests") === "true";

/** What the handler answers a request. */
export type Answer =
  | { state: "in_progress"; comment: string }
  | { state: "accepted"; starts_at: string; comment: string }
  | { state: "declined"; suggestion?: Suggestion; comment: string };

export function answerRequest(
  client: TilePageProps["client"],
  moduleId: string,
  id: number,
  answer: Answer,
): Promise<void> {
  return client.writeModule(moduleId, "POST", `/games/requests/${id}/state`, answer);
}

/** What the clash rules say of the game at an exact start: a warning only. */
export async function checkTime(
  client: TilePageProps["client"],
  moduleId: string,
  id: number,
  startsAt: string,
): Promise<Verdict> {
  const path = `/games/requests/${id}/check`;
  const body = { starts_at: startsAt };
  return (await client.postModule<{ verdict: Verdict }>(moduleId, path, body)).verdict;
}

/** Deletes the reader's open request; false when the handler got no mail. */
export async function takeBack(
  client: TilePageProps["client"],
  moduleId: string,
  id: number,
): Promise<boolean> {
  const path = `/games/requests/${id}/take-back`;
  return (await client.postModule<{ mailed: boolean }>(moduleId, path, {})).mailed;
}

/** What came of Send to coaches: how many got mail, and who got none. */
export interface SentToCoaches {
  mailed: number;
  without_mail: { name: string; why: "no_user" | "no_address" | "failed" }[];
}

export function sendToCoaches(
  client: TilePageProps["client"],
  moduleId: string,
  requests: number[],
): Promise<SentToCoaches> {
  const path = "/games/requests/send-to-coaches";
  return client.postModule<SentToCoaches>(moduleId, path, { requests });
}

/** Ends these requests: they are then shown to nobody. */
export function closeRequests(
  client: TilePageProps["client"],
  moduleId: string,
  requests: number[],
): Promise<void> {
  return client.writeModule(moduleId, "POST", "/games/requests/close", { requests });
}

/** Says that the change of the game is seen: the request stays as it is. */
export function keepOpen(
  client: TilePageProps["client"],
  moduleId: string,
  id: number,
): Promise<void> {
  return client.writeModule(moduleId, "POST", `/games/requests/${id}/keep-open`, {});
}

/** Reads the sent requests where `wanted`, and again after each `changed`. */
export function useSent(
  client: TilePageProps["client"],
  moduleId: string,
  wanted: boolean,
  changed: number,
) {
  const [sent, setSent] = useState<Sent | null>(null);
  const [unread, setUnread] = useState(false);

  useEffect(() => {
    if (!wanted) return;
    let current = true;
    client.readModule<Sent>(moduleId, "/games/requests/sent").then(
      (read) => {
        if (!current) return;
        setSent(read);
        setUnread(false);
      },
      () => {
        if (current) setUnread(true);
      },
    );
    return () => {
      current = false;
    };
  }, [client, moduleId, wanted, changed]);

  return { sent, unread };
}
