import type { ReactNode } from "react";

const tones = {
  /** A plain fact, such as a group someone is in. */
  neutral: { light: "bg-border/50 text-text", dark: "bg-on-hero/10 text-on-hero" },
  /** What goes with the main action, such as who may administer. */
  primary: {
    light: "bg-primary-tint text-primary-ink",
    dark: "bg-primary-on-dark/10 text-primary-on-dark",
  },
  /** A second kind of mark, to tell it from the first. */
  secondary: {
    light: "bg-secondary-tint text-secondary-ink",
    dark: "bg-secondary-on-dark/10 text-secondary-on-dark",
  },
  /** What should be noticed, such as something new. */
  accent: {
    light: "bg-accent-tint text-accent-ink",
    dark: "bg-accent-on-dark/10 text-accent-on-dark",
  },
  /** What is wrong or cannot be used, such as a disabled account. */
  danger: { light: "bg-danger/10 text-danger", dark: "bg-danger-on-dark/10 text-danger-on-dark" },
};

interface BadgeProps {
  children: ReactNode;
  tone?: keyof typeof tones;
  /** The surface it is on: `dark` for the hero. */
  on?: "light" | "dark";
}

/**
 * A word or two that mark something, such as a group someone is in, or that
 * something is switched off. It is not a button.
 */
export function Badge({ children, tone = "neutral", on = "light" }: BadgeProps) {
  return (
    <span
      className={`inline-block w-fit rounded-full px-2.5 py-0.5 text-xs font-semibold ${tones[tone][on]}`}
    >
      {children}
    </span>
  );
}
