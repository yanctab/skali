import { Note } from "@skali/kit";
import { dayName } from "../schedule";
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

/** That the weekly mail is held, why, and what gets the post out. */
export function HeldNote({ held }: { held: Held }) {
  const { saturday, reason, game, side } = held;
  const why = said({
    code: reason,
    blocks: true,
    game: game ?? undefined,
    side: side ?? undefined,
  });
  return (
    <Note tone="error">
      {calendarTexts.heldNote(dayName(saturday))} {why}{" "}
      {reason === "no_background" ? calendarTexts.heldThenSent : calendarTexts.heldByHand}
    </Note>
  );
}
