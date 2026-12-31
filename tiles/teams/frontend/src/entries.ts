import { ApiError, type Client } from "@skali/client";
import { addDays, inWords } from "@skali/kit";
import { teamsTexts } from "./texts";

/** What is added to a team by hand. */
export type Kind = "coach" | "practice";

export interface CoachValues {
  name: string;
  /** Empty when none is written. */
  role: string;
  /** The user picked for the name, if one is. */
  user?: number;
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

/** The field and words of a reason that the form can set right. */
function ofField(reason: string): Wrong | null {
  if (reason === "name_empty") return { field: "name", words: teamsTexts.coachNeedsName };
  if (reason === "weekday_unknown") return { field: "weekday", words: teamsTexts.weekdayUnknown };
  if (reason === "start_invalid") return { field: "starts_at", words: teamsTexts.startInvalid };
  if (reason === "end_invalid") return { field: "ends_at", words: teamsTexts.endInvalid };
  if (reason === "end_not_after_start") {
    return { field: "ends_at", words: teamsTexts.endNotAfterStart };
  }
  return null;
}

/** Why the server did nothing with an entry of this team, by its reason. */
export function entryRefusal(error: unknown, team: string): Wrong {
  const reason = (error instanceof ApiError ? error.reason : null) ?? "";
  const field = ofField(reason);
  if (field) return field;
  const words = () => {
    if (reason === "entry_crawled") return teamsTexts.entryCrawled;
    if (reason === "team_removed") return teamsTexts.teamIsRemoved(team);
    if (reason === "team_unknown") return teamsTexts.teamGone(team);
    if (reason === "coach_unknown") return teamsTexts.coachGone(team);
    if (reason === "practice_unknown") return teamsTexts.practiceGone(team);
    if (reason === "user_unknown") return teamsTexts.userGone;
    if (reason === "coach_linked") return teamsTexts.coachHasUser(team);
    if (reason === "forbidden") return teamsTexts.registerForbidden;
    if (reason === "name_exists") return teamsTexts.userNameExists;
    // The answer may have been lost, so it may have been done all the same
    return teamsTexts.entryUnsure(team);
  };
  return { field: null, words: words() };
}

/** From Monday, as the server names them. */
export const weekdays = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];

/** A weekday as it stands within a sentence: `Monday`, and in Swedish `måndag`. */
export const dayName = (weekday: string) =>
  // 1 January 2024 was a Monday
  inWords(addDays("2024-01-01", weekdays.indexOf(weekday)), { weekday: "long" });
