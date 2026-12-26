import type { ReactNode } from "react";

/** The look of the link home in a `TopBar`: the logo and, cut off if long, the name. */
export const brandClass =
  "-mx-3 flex min-w-0 items-center gap-2.5 rounded-full px-3 py-1 font-display text-brand font-extrabold text-on-hero no-underline transition-[background-color] duration-(--motion-duration) ease-(--motion-ease) hover:bg-on-hero/10";

/**
 * The bar at the top of every page, which stays there. It has no line under it:
 * it is one dark surface with the band or the panel below.
 */
export function TopBar({ children }: { children: ReactNode }) {
  return (
    <header className="surface-dark top-bar sticky top-0 z-20 h-15 px-4 sm:px-6">
      <div className="mx-auto flex h-full max-w-6xl items-center gap-3">{children}</div>
    </header>
  );
}
