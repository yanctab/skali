import type { ReactNode } from "react";

// In a link or a button the chip fills with the accent under the pointer
const fill =
  "transition-[background-color,color] duration-(--motion-duration) ease-(--motion-ease) [@media(hover:hover)]:in-[a:hover,button:hover]:bg-accent [@media(hover:hover)]:in-[a:hover,button:hover]:text-on-accent";

interface IconChipProps {
  /** The icon, which takes the chip's text colour. It says nothing of its own. */
  children: ReactNode;
}

/**
 * An icon in a tinted square, to mark what a panel or a row is about. For light
 * surfaces.
 */
export function IconChip({ children }: IconChipProps) {
  return (
    <span
      aria-hidden
      className={`inline-flex size-11 shrink-0 items-center justify-center rounded-xl bg-primary-tint text-primary-ink ${fill}`}
    >
      {children}
    </span>
  );
}
