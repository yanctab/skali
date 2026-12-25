import { ApiError, type Client } from "@skali/client";

/** What is added to a team by hand. */
export type Kind = "coach" | "practice";

export interface CoachValues {
  name: string;
  /** Empty when none is written. */
  role: string;
}

export interface PracticeValues {
  /** In English and lower case, such as `monday`; empty until one is chosen. */
  weekday: string;
  starts_at: string;
  ends_at: string;
  venue: string;
  note: string;
}

export type EntryValues = CoachValues | PracticeValues;

/** Why nothing was done. */
export interface Wrong {
  /** The field of the form to say it at; null when the form cannot set it right. */
  field: string | null;
  words: string;
}

/** Adds the entry, or with its id changes it. */
export function writeEntry(
  client: Client,
  moduleId: string,
  team: number,
  kind: Kind,
  entry: number | null,
  values: EntryValues,
): Promise<void> {
  const path = entryPath(team, kind, entry);
  return client.writeModule(moduleId, entry === null ? "POST" : "PUT", path, values);
}

export function entryPath(team: number, kind: Kind, entry: number | null): string {
  const what = kind === "coach" ? "coaches" : "practices";
  const path = `/admin/teams/${team}/${what}`;
  return entry === null ? path : `${path}/${entry}`;
}

/** The field and words of each reason that the form can set right. */
const ofFields: Record<string, Wrong> = {
  name_empty: { field: "name", words: "A coach needs a name. Write one and try again." },
  weekday_unknown: { field: "weekday", words: "Choose a weekday." },
  start_invalid: {
    field: "starts_at",
    words: "Write when the practice starts, in hours and minutes.",
  },
  end_invalid: { field: "ends_at", words: "Write when the practice ends, in hours and minutes." },
  end_not_after_start: { field: "ends_at", words: "The end has to be later than the start." },
};

/** Why the server did nothing with an entry of this team, by its reason. */
export function entryRefusal(error: unknown, team: string): Wrong {
  const reason = (error instanceof ApiError ? error.reason : null) ?? "";
  if (ofFields[reason]) return ofFields[reason];
  const words: Record<string, string> = {
    entry_crawled: "This comes from Svenskalag. Change it there, and the next sync brings it here.",
    team_removed: `${team} is removed, so nothing was added. Restore it on the Teams tab first.`,
    team_unknown: `${team} is no longer there.`,
    coach_unknown: `That coach of ${team} is no longer there.`,
    practice_unknown: `That practice of ${team} is no longer there.`,
  };
  // The answer may have been lost, so it may have been done all the same
  const unsure = `That may not have worked for ${team}. Check the Teams tab, then try again.`;
  return { field: null, words: words[reason] ?? unsure };
}

/** A weekday as it is read, such as `Monday`. */
export const dayName = (weekday: string) => weekday.charAt(0).toUpperCase() + weekday.slice(1);
