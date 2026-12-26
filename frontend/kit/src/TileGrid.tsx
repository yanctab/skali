import type { ReactNode } from "react";

interface TileGridProps {
  /** The name of this group of tiles; left out, the grid stands alone. */
  title?: string;
  /** An `<li>` to each tile. */
  children: ReactNode;
}

/** A group of tiles on the dark surface, one across on a phone and three from a middle width. */
export function TileGrid({ title, children }: TileGridProps) {
  return (
    <section>
      {title !== undefined && <h2 className="mb-3 font-body text-lg/[1.1] font-bold">{title}</h2>}
      <ul className="grid grid-cols-1 gap-3.5 md:grid-cols-3">{children}</ul>
    </section>
  );
}
