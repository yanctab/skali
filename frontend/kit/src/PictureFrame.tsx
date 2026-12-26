import type { ReactNode } from "react";

/** The edge around a picture, as wide as the picture; what is laid over it goes in too. */
export function PictureFrame({ children }: { children: ReactNode }) {
  return (
    <div className="relative w-fit max-w-full self-start overflow-hidden rounded-box border border-border">
      {children}
    </div>
  );
}
