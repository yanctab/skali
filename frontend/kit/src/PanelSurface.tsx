import type { ReactNode } from "react";

interface PanelSurfaceProps {
  /** Room for a box that opens under the last row and is as high as the window. */
  roomBelow?: boolean;
  children: ReactNode;
}

/**
 * The dark surface that the panel of tiles stands on: both glows, at least down
 * to the bottom of the window under the menu bar, its content centred. The
 * `PageFooter` that follows stands on its foot.
 */
export function PanelSurface({ roomBelow = false, children }: PanelSurfaceProps) {
  // 3.75rem of it is the page's footer, which stands on this surface
  const foot = roomBelow ? "pb-[100dvh]" : "pb-29 md:pb-35";
  return (
    <div
      className={`surface-dark panel-glow under-bar min-h-[calc(100dvh-3.75rem)] px-4 pt-9 md:px-6 md:pt-16 ${foot}`}
    >
      <div className="mx-auto max-w-6xl">{children}</div>
    </div>
  );
}
