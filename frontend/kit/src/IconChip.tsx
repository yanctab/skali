import type { ReactNode } from "react";

const tones = {
  primary: {
    light: "bg-primary-tint text-primary-ink",
    dark: "bg-primary-on-dark/10 text-primary-on-dark",
  },
  secondary: {
    light: "bg-secondary-tint text-secondary-ink",
    dark: "bg-secondary-on-dark/10 text-secondary-on-dark",
  },
  accent: {
    light: "bg-accent-tint text-accent-ink",
    dark: "bg-accent-on-dark/10 text-accent-on-dark",
  },
};

// In a link or a button the chip fills with the accent under the pointer
const fill =
  "transition-[background-color,color] duration-(--motion-duration) ease-(--motion-ease) link-hover:bg-accent link-hover:text-on-accent";

interface IconChipProps {
  /** The icon, which takes the chip's text colour. It says nothing of its own. */
  children: ReactNode;
  /** The role that tints it; one tone for things of one kind. */
  tone?: keyof typeof tones;
  /** The surface it is on: `dark` for the hero. */
  on?: "light" | "dark";
}

/**
 * An icon in a tinted square, to mark what a panel or a row is about.
 */
export function IconChip({ children, tone = "primary", on = "light" }: IconChipProps) {
  return (
    <span
      aria-hidden
      className={`inline-flex size-10 shrink-0 items-center justify-center rounded-box ${tones[tone][on]} ${fill}`}
    >
      {children}
    </span>
  );
}
