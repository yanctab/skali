import { Note } from "@skali/kit";
import { dayInText } from "../schedule";
import { calendarTexts } from "../texts";
import { said, type Check } from "./checks";

/** A weekend whose weekly mail is held, as the record has it. */
export interface Held {
  saturday: string;
  /** Why the picture cannot be made, as a check's code. */
  reason: string;
  game: string | null;
  side: Check["side"] | null;
}

/**
 * Why the weekend is held. That games do not fit is told without what to do,
 * which the note says once, after it.
 */
function why({ reason, game, side }: Held): string {
  if (reason === "row_too_wide_for_area") {
    const tooWide = side === "home" ? calendarTexts.heldTooWideHome : calendarTexts.heldTooWideAway;
    return tooWide(game ?? "");
  }
  if (reason === "too_many_games_for_area") return calendarTexts.heldTooMany;
  if (reason === "render_failed") return calendarTexts.heldNotDrawn;
  return said({ code: reason, blocks: true });
}

/** What gets the post out: a background, a new one, or a send by hand. */
function todo(reason: string): string {
  if (reason === "no_background") return calendarTexts.heldThenSent;
  if (reason === "render_failed") return calendarTexts.heldNewBackground;
  return calendarTexts.heldByHand;
}

/** That the weekly mail is held, why, and what gets the post out. */
export function HeldNote({ held }: { held: Held }) {
  return (
    <Note tone="error">
      {calendarTexts.heldNote(dayInText(held.saturday))} {why(held)} {todo(held.reason)}
    </Note>
  );
}
