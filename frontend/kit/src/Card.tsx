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
  /** Shown faded and without a fill: there is nothing to open. */
  disabled?: boolean;
  /** Turned off: shown grey with a dashed border. It can still be selected. */
  switchedOff?: boolean;
  selected?: boolean;
}

// In a link or a button the card answers to the pointer. The link's hover, not
// the card's own: a lifted card would slip from under the pointer at its edge
const interactive =
  "transition-[translate,background-color] duration-(--motion-duration) ease-(--motion-ease) motion-safe:link-hover:-translate-y-(--motion-lift) link-hover:bg-[var(--theme-tile-fill-hover,color-mix(in_oklab,var(--theme-on-hero)_13%,transparent))]";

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
  disabled = false,
  switchedOff = false,
  selected = false,
}: CardProps) {
  // Faded by the text's colour, not by opacity: it has to stay readable, also
  // on the lighter fill of a card under the pointer
  const faded = disabled || switchedOff;
  // Over an image background the theme fills every card, faded ones too
  const look = switchedOff
    ? "border-dashed border-on-hero/40 bg-[var(--theme-tile-fill,transparent)]"
    : disabled
      ? "border-on-hero/14 bg-[var(--theme-tile-fill,transparent)]"
      : "border-on-hero/18 bg-[var(--theme-tile-fill,color-mix(in_oklab,var(--theme-on-hero)_7%,transparent))]";
  const colour = faded ? "text-on-hero/66 link-hover:text-on-hero/85" : "text-on-hero";
  const mark = faded ? "" : "text-accent";
  // Spans only, so that a card may be put in a button
  return (
    <span
      className={`flex h-full flex-col rounded-2xl border p-5 ${look} ${colour} ${interactive} ${
        selected ? "outline-3 outline-offset-2 outline-accent" : ""
      }`}
    >
      <span className="flex items-center gap-2">
        {icon && (
          <span aria-hidden className={`shrink-0 ${mark}`}>
            {icon}
          </span>
        )}
        <span className="min-w-0 flex-1 text-[1.0625rem] leading-snug font-semibold break-words">
          {title}
        </span>
        {sign && (
          <span aria-hidden className={`shrink-0 ${mark}`}>
            {sign}
          </span>
        )}
      </span>
      {description && (
        <span
          className={`mt-1.5 text-[0.9375rem] leading-snug break-words ${faded ? "" : "text-on-hero/77"}`}
        >
          {description}
        </span>
      )}
      {status && <span className="mt-auto pt-2.5 text-sm font-semibold">{status}</span>}
      {badge && (
        // At the foot, so that the badges of a row line up
        <span className={`flex break-words ${status ? "pt-2" : "mt-auto pt-3"}`}>
          <Badge on="dark">{badge}</Badge>
        </span>
      )}
    </span>
  );
}
