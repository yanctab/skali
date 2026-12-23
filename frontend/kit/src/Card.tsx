import type { PointerEvent, ReactNode } from "react";

interface CardProps {
  /** Left out, or empty, the card starts with its title. */
  icon?: ReactNode;
  title: string;
  /** Left out, or empty, nothing takes its place. */
  description?: string;
  /** A small picture at the end of the title's row. The words are in `status`. */
  sign?: ReactNode;
  status?: string;
  /** Shown faded and without a fill: there is nothing to open. */
  disabled?: boolean;
  /** Turned off: shown grey with a dashed border. It can still be selected. */
  switchedOff?: boolean;
  selected?: boolean;
}

// In a link or a button the card answers to the pointer. The link's hover, not
// the card's own: a lifted card would slip from under the pointer at its edge.
// A browser keeps the hover on what was tapped last. `(hover: hover)` does not
// stop that where the main pointer can hover, as on a laptop with a touch screen
// and on some phones, so a card that was touched answers no hover at all
const interactive =
  "transition-[translate,background-color] duration-(--motion-duration) ease-(--motion-ease) motion-safe:[@media(hover:hover)]:not-data-touch:in-[a:hover,button:hover]:-translate-y-(--motion-lift) [@media(hover:hover)]:not-data-touch:in-[a:hover,button:hover]:bg-[var(--theme-tile-fill-hover,color-mix(in_oklab,var(--theme-on-hero)_13%,transparent))]";

/** Marks a card while the pointer on it is a finger. */
function markTouch(event: PointerEvent<HTMLElement>) {
  event.currentTarget.toggleAttribute("data-touch", event.pointerType === "touch");
}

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
  const colour = faded
    ? "text-on-hero/66 [@media(hover:hover)]:not-data-touch:in-[button:hover]:text-on-hero/85"
    : "text-on-hero";
  const mark = faded ? "" : "text-accent";
  // Spans only, so that a card may be put in a button
  return (
    <span
      // Also on a move: after a tap the mouse may move without entering anew
      onPointerEnter={markTouch}
      onPointerMove={markTouch}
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
    </span>
  );
}
