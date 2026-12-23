import type { ReactNode } from "react";

/**
 * A word or two that mark something, such as a group someone is in, or that
 * something is switched off. It is not a button. For light surfaces.
 */
export function Badge({ children }: { children: ReactNode }) {
  return (
    <span className="inline-block rounded-full bg-border/50 px-2.5 py-0.5 text-xs font-semibold text-text">
      {children}
    </span>
  );
}
