import type { ReactNode } from "react";

const tones = {
  /** A plain fact, such as a group someone is in. */
  neutral: { light: "bg-border/70 text-text", dark: "bg-on-hero/12 text-on-hero" },
  /** What goes with the main action, such as who may administer. */
  primary: {
    light: "bg-primary-tint text-primary-ink",
    dark: "bg-primary-on-dark/14 text-primary-on-dark",
  },
  /** A second kind of mark, to tell it from the first. */
  secondary: {
    light: "bg-secondary-tint text-secondary-ink",
    dark: "bg-secondary-on-dark/14 text-secondary-on-dark",
  },
  /** What should be noticed, such as something new. */
  accent: {
    light: "bg-accent-tint text-accent-ink",
    dark: "bg-accent-on-dark/14 text-accent-on-dark",
  },
  /** What is wrong or cannot be used, such as a disabled account. */
  danger: { light: "bg-danger/10 text-danger", dark: "bg-danger-on-dark/14 text-danger-on-dark" },
};

interface BadgeProps {
  children: ReactNode;
  tone?: keyof typeof tones;
  /** The surface it is on: `dark` for the hero. */
  on?: "light" | "dark";
}

/**
 * A word or two that mark something, such as a group someone is in, or that
 * something is switched off. It is not a button. A long one, such as a team's
 * full name, wraps within its line rather than run out of it.
 */
export function Badge({ children, tone = "neutral", on = "light" }: BadgeProps) {
  return (
    <span
      className={`inline-flex w-fit items-center rounded-full px-2.5 py-px text-badge font-[650] max-w-full break-words ${tones[tone][on]}`}
    >
      {children}
    </span>
  );
}
