import type { ClashKind, TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import type { CalendarEvent } from "./schedule";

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
  /** Set for an admin, who may ask for any team's game. */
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
