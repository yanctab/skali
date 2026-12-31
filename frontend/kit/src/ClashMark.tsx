import { kitTexts } from "./texts";

export type ClashKind = "clash" | "tight" | "same-cup" | "not-final" | "no-coach";

const fills: Record<ClashKind, string> = {
  clash: "bg-danger text-surface",
  tight: "bg-accent text-on-accent",
  // The mildest, and so the quietest
  "same-cup": "bg-field text-text",
  // A quieter Tight: it may clash, once the time is final. Pale, not the see-through
  // tint: on a grey card that would be too dark for its ink
  "not-final": "bg-accent-pale text-accent-ink",
  "no-coach": "bg-text text-surface",
};

/** The word of a kind, such as for the name of what carries the mark. */
export const clashWord = (kind: ClashKind): string =>
  ({
    clash: kitTexts.clash,
    tight: kitTexts.tight,
    "same-cup": kitTexts.sameCup,
    "not-final": kitTexts.notFinal,
    "no-coach": kitTexts.noCoach,
  })[kind];

/**
 * Something is wrong with when an event is: a filled mark with its word, which
 * says it without the colour.
 */
export function ClashMark({ kind }: { kind: ClashKind }) {
  return (
    <span
      className={`inline-flex w-fit max-w-full items-center rounded-sm px-1.5 text-badge font-bold break-words ${fills[kind]}`}
    >
      {clashWord(kind)}
    </span>
  );
}
