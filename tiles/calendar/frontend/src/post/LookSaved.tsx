import { Message } from "@skali/kit";
import { calendarTexts } from "../texts";

/** Why a saved look has no new sample, by the server's reason. */
function why(reason: string) {
  if (reason === "no_background") return calendarTexts.sampleNoBackground;
  if (reason === "too_many_games_for_area") return calendarTexts.sampleTooMany;
  if (reason === "row_too_wide_for_area") return calendarTexts.sampleTooWide;
  return calendarTexts.sampleNotDrawn;
}

/** What a save of the look did; `sample` is why the sample stays as it was. */
export function LookSaved({ sample }: { sample: string | null }) {
  return (
    <>
      <p role="status">{sample ? calendarTexts.lookSaved : calendarTexts.lookAndSampleSaved}</p>
      {sample && <Message>{why(sample)}</Message>}
    </>
  );
}
