import type { ReactNode } from "react";

/** A quiet remark on a dark surface: what to know, with nothing gone wrong. */
export function Note({ children }: { children: ReactNode }) {
  // Nothing to use, so it lies flat. Over an image the hero lies under it, as
  // under the glass
  return (
    <p className="rounded-box border border-on-hero/16 bg-(--theme-glass-under) px-4 py-3 text-detail">
      {children}
    </p>
  );
}
