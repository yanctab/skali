import type { ReactNode } from "react";

interface PanelSurfaceProps {
  /** Room for a box that opens under the last row and is as high as the window. */
  roomBelow?: boolean;
  children: ReactNode;
}

/**
 * The dark surface that the panel of tiles stands on: both glows, at least down
 * to the bottom of the window under the menu bar, its content centred.
 */
export function PanelSurface({ roomBelow = false, children }: PanelSurfaceProps) {
  const foot = roomBelow ? "pb-[calc(100dvh-3.75rem)]" : "pb-14 md:pb-20";
  return (
    <div
      className={`surface-dark panel-glow under-bar min-h-[calc(100dvh-3.75rem)] px-4 pt-9 md:px-6 md:pt-16 ${foot}`}
    >
      <div className="mx-auto max-w-6xl">{children}</div>
    </div>
  );
}
