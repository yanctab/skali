import { tones, type GridEvent } from "./calendar";
import { ColourDot } from "./ColourDot";

/** The dot of an event: its team's colour, or else its kind's. */
export function Dot({ tone, colour }: Pick<GridEvent, "tone" | "colour">) {
  if (colour) return <ColourDot colour={colour} />;
  return <span className={`size-2 rounded-full ${tones[tone].dot}`} />;
}
