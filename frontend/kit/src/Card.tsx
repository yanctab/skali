import type { ReactNode } from "react";
import { Badge } from "./Badge";

interface CardProps {
  /** Left out, or empty, the card starts with its title. */
  icon?: ReactNode;
  title: string;
  /** Left out, or empty, nothing takes its place. */
  description?: string;
  /** A small picture at the end of the title's row. The words are in `status`. */
  sign?: ReactNode;
  status?: string;
  /** A few words that mark the card, such as who has access; drawn at its foot. */
  badge?: string;
  /** `accent` for a badge that says something needs doing. */
  badgeTone?: "neutral" | "accent";
  /** Shown faded and without a fill: there is nothing to open. */
  disabled?: boolean;
  /** Turned off: shown grey with a dashed border. It can still be selected. */
  switchedOff?: boolean;
  selected?: boolean;
}

// In a link or a button the card answers to the pointer. The link's hover, not
// the card's own: a lifted card would slip from under the pointer at its edge.
// Pressed, it is not lifted, and so settles back
const interactive =
  "transition-[translate,box-shadow,border-color,background-color,color] duration-(--motion-duration) ease-(--motion-ease)";
// What can be opened is glass with depth; it lifts and its shadow grows
const raised = [
  "glass shadow-tile [--motion-lift:3px]",
  "link-hover:glass-hover link-hover:border-glass-line-hover link-hover:shadow-tile-hover",
  "motion-safe:link-hover:-translate-y-(--motion-lift)",
  "motion-safe:in-[a:active,button:active]:link-hover:translate-none",
].join(" ");

/**
 * The link or button around a `Card`: as large as its place in the grid, with
 * the card's corners for the focus ring and no look of a link.
 */
export const cardTargetClass =
  "block h-full w-full cursor-pointer rounded-tile text-left no-underline";

/**
 * One see-through card of a grid on a dark surface. To make it lead somewhere,
 * put it in a link or a button.
 */
export function Card({
  icon,
  title,
  description,
  sign,
  status,
  badge,
  badgeTone,
  disabled = false,
  switchedOff = false,
  selected = false,
}: CardProps) {
  // What cannot be opened lies flat: depth says what can be used. It is faded
  // by the text's colour, not by opacity, so that it stays readable. Over an
  // image the hero lies under it, as under the glass
  const faded = disabled || switchedOff;
  const look = switchedOff
    ? "border-dashed border-on-hero/40 bg-(--theme-glass-under)"
    : disabled
      ? "border-on-hero/16 bg-(--theme-glass-under)"
      : `border-glass-line ${raised}`;
  const colour = faded ? "text-on-hero/70 link-hover:text-on-hero/85" : "text-on-hero";
  const mark = faded ? "" : "text-accent";
  // Spans only, so that a card may be put in a button
  return (
    <span
      className={`flex h-full flex-col rounded-tile border p-5 ${look} ${colour} ${interactive} ${
        selected ? "outline-3 outline-offset-2 outline-accent" : ""
      }`}
    >
      <span className="flex items-center gap-2.5">
        {icon && (
          <span aria-hidden className={`shrink-0 ${mark}`}>
            {icon}
          </span>
        )}
        <span className="min-w-0 flex-1 text-tile-title font-[650] break-words">{title}</span>
        {sign && (
          <span aria-hidden className={`shrink-0 ${mark}`}>
            {sign}
          </span>
        )}
      </span>
      {description && (
        <span className={`mt-1.5 text-detail break-words ${faded ? "" : "text-on-hero/80"}`}>
          {description}
        </span>
      )}
      {(status || badge) && (
        // At the foot, so that the marks of a row line up
        <span className="mt-auto flex flex-wrap items-center gap-2 pt-3 text-sm font-[650] break-words">
          {status && <span>{status}</span>}
          {badge && (
            <Badge on="dark" tone={badgeTone}>
              {badge}
            </Badge>
          )}
        </span>
      )}
    </span>
  );
}
