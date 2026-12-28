import { dateFormat } from "@skali/kit";
import { calendarTexts } from "../texts";

/** One thing to tell before sending, as the server's checks have it. */
export interface Check {
  code: string;
  /** Whether it stops a send; `no_recipients` only one to everyone. */
  blocks: boolean;
  game?: string;
  side?: "home" | "away";
  /** When the weekend's post went out already. */
  sent_at?: string;
  /** Who sent it then, or null for the weekly mail. */
  by?: string | null;
  reached?: number;
}

/** In the reader's own time. */
const moment = dateFormat({
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});

/** What a check says, in the page's words. */
export function said({ code, game = "", side, sent_at, by, reached = 0 }: Check): string {
  switch (code) {
    case "mail_not_configured":
      return calendarTexts.checkMailNotConfigured;
    case "mail_password_unreadable":
      return calendarTexts.checkPasswordUnreadable;
    case "test_inbox":
      return calendarTexts.checkTestInbox;
    case "no_recipients":
      return calendarTexts.checkNoRecipients;
    case "no_home_games":
      return calendarTexts.checkNoHomeGames;
    case "no_rows":
      return calendarTexts.checkNoRows;
    case "no_background":
      return calendarTexts.checkNoBackground;
    case "row_too_wide_for_area":
      return side === "home"
        ? calendarTexts.pictureTooWideHome(game)
        : calendarTexts.pictureTooWideAway(game);
    case "too_many_games_for_area":
      return calendarTexts.pictureTooMany;
    case "sent_already":
      return calendarTexts.checkSentAlready(
        sent_at ? moment.format(new Date(sent_at)) : "",
        by ?? null,
        reached,
      );
    default:
      return calendarTexts.checkUnknown;
  }
}
