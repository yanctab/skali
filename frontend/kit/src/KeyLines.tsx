import type { ReactNode } from "react";

/** A few short lines that are a panel's matter, each an `<li>`. For light surfaces. */
export function KeyLines({ children }: { children: ReactNode }) {
  return (
    <ul className="font-display text-section-title font-extrabold text-primary-ink">{children}</ul>
  );
}
