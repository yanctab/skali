import type { ReactNode } from "react";

// A tint and the main colour under the pointer, over the whole row, which all
// of it opens. Nothing moves
const look =
  "-mx-1.5 cursor-pointer rounded-md px-1.5 py-0.5 font-semibold transition-[background-color,color] duration-(--motion-duration) ease-(--motion-ease) hover:bg-primary-tint hover:text-primary-ink";

/**
 * The heading that opens and closes a part of a page: put it first in a
 * `<details>`. For light surfaces.
 */
export function Summary({ children }: { children: ReactNode }) {
  return <summary className={look}>{children}</summary>;
}
