/** How many events a page holds. */
const PAGE = 50;

/** Where a page of the list is: forward from today, or back before it. */
export interface PageAt {
  earlier: boolean;
  /** How many events of that direction are already shown. */
  offset: number;
}

/** The path that reads a page of events, under the routes of a tile's `prefix`. */
export function eventsPath(prefix: string, today: string, { earlier, offset }: PageAt): string {
  const query = new URLSearchParams({
    [earlier ? "before" : "from"]: today,
    limit: String(PAGE),
    offset: String(offset),
  });
  return `${prefix}/events?${query}`;
}
