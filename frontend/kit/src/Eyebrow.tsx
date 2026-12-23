import type { ReactNode } from "react";

/**
 * A few words over a title that say what kind of thing follows. For light
 * surfaces.
 */
export function Eyebrow({ children }: { children: ReactNode }) {
  return (
    <p className="text-xs font-semibold tracking-widest break-words text-secondary-ink uppercase">
      {children}
    </p>
  );
}
