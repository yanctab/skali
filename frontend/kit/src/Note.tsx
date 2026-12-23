import type { ReactNode } from "react";

/** A quiet remark on a dark surface: what to know, with nothing gone wrong. */
export function Note({ children }: { children: ReactNode }) {
  // Over an image background the theme fills it, as it fills the cards
  return (
    <p className="rounded-2xl border border-on-hero/20 bg-[var(--theme-tile-fill,color-mix(in_oklab,var(--theme-on-hero)_5%,transparent))] px-4 py-3 text-sm">
      {children}
    </p>
  );
}
