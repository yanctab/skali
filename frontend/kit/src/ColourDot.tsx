// The classes are written out: Tailwind reads them here
const fills = {
  1: { light: "bg-team-1", dark: "bg-team-1-on-dark" },
  2: { light: "bg-team-2", dark: "bg-team-2-on-dark" },
  3: { light: "bg-team-3", dark: "bg-team-3-on-dark" },
  4: { light: "bg-team-4", dark: "bg-team-4-on-dark" },
  5: { light: "bg-team-5", dark: "bg-team-5-on-dark" },
  6: { light: "bg-team-6", dark: "bg-team-6-on-dark" },
  7: { light: "bg-team-7", dark: "bg-team-7-on-dark" },
  8: { light: "bg-team-8", dark: "bg-team-8-on-dark" },
  9: { light: "bg-team-9", dark: "bg-team-9-on-dark" },
  10: { light: "bg-team-10", dark: "bg-team-10-on-dark" },
  11: { light: "bg-team-11", dark: "bg-team-11-on-dark" },
  12: { light: "bg-team-12", dark: "bg-team-12-on-dark" },
  13: { light: "bg-team-13", dark: "bg-team-13-on-dark" },
  14: { light: "bg-team-14", dark: "bg-team-14-on-dark" },
  15: { light: "bg-team-15", dark: "bg-team-15-on-dark" },
  16: { light: "bg-team-16", dark: "bg-team-16-on-dark" },
};

/** One of the sixteen team colours, by its number in the set. */
export type TeamColour = keyof typeof fills;

/** The set of team colours, in the order they are handed out. */
export const teamColours = Object.keys(fills).map(Number) as TeamColour[];

interface ColourDotProps {
  colour: TeamColour;
  /** The surface it is on: `dark` for the hero. */
  on?: "light" | "dark";
}

/**
 * A team's colour. It says nothing by itself, also not to a screen reader: the
 * team's name stands beside it or in the name of what carries it.
 */
export function ColourDot({ colour, on = "light" }: ColourDotProps) {
  return (
    <span
      aria-hidden
      className={`inline-block size-3 shrink-0 rounded-full ${fills[colour][on]}`}
    />
  );
}
