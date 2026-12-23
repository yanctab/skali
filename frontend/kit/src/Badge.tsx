import type { ReactNode } from "react";

const tones = {
  /** A plain fact, such as a group someone is in. */
  neutral: "bg-border/50 text-text",
  /** What goes with the main action, such as who may administer. */
  primary: "bg-primary-tint text-primary-ink",
  /** A second kind of mark, to tell it from the first. */
  secondary: "bg-secondary-tint text-secondary-ink",
  /** What should be noticed, such as something new. */
  accent: "bg-accent-tint text-accent-ink",
  /** What is wrong or cannot be used, such as a disabled account. */
  danger: "bg-danger/10 text-danger",
};

interface BadgeProps {
  children: ReactNode;
  tone?: keyof typeof tones;
}

/**
 * A word or two that mark something, such as a group someone is in, or that
 * something is switched off. It is not a button. For light surfaces.
 */
export function Badge({ children, tone = "neutral" }: BadgeProps) {
  return (
    <span
      className={`inline-block w-fit rounded-full px-2.5 py-0.5 text-xs font-semibold ${tones[tone]}`}
    >
      {children}
    </span>
  );
}
