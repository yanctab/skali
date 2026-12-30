import type { TilePageProps } from "@skali/kit";
import type { Filter, Kind, Origin } from "./query";
import { views, type View } from "./view";

/** What of a calendar page is found again. The date is not: a page opens on today. */
export interface Shown {
  filter: Filter;
  view: View;
}

/** How it is written, on the server and in the browser alike. */
interface Saved {
  teams: string[];
  /** This and the two boxes are missing where nothing was picked or ticked. */
  coaches?: string[];
  clashes?: boolean;
  other_halls?: boolean;
  season: string;
  kinds: Kind[];
  origins: Origin[];
  club_events: boolean;
  view: View;
}

function toSaved({ filter, view }: Shown): Saved {
  const { club, otherHalls, ...kept } = filter;
  return { ...kept, other_halls: otherHalls, club_events: club, view };
}

/** As far as the browser's local storage is used here. */
export type BrowserStorage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/**
 * The filter of one tile: a logged-in user's is kept by the server, a
 * visitor's by the browser, under the tile's id.
 */
export function savedCalendar(
  client: TilePageProps["client"],
  moduleId: string,
  tileId: string,
  prefix: string,
  // Asked for at each use: a browser can refuse to give it
  storage: () => BrowserStorage = () => window.localStorage,
) {
  const path = `${prefix}/filter`;
  let user: ReturnType<typeof client.me> | undefined;
  const loggedIn = async () => (await (user ??= client.me())) !== null;
  // One save at a time, so that the last change is the one that is kept
  let saving: Promise<void> = Promise.resolve();

  return {
    /** What was saved; null when nothing was. */
    async read(): Promise<Shown | null> {
      const saved = (await loggedIn())
        ? (await client.readModule<{ filter: Saved | null }>(moduleId, path)).filter
        : fromBrowser();
      if (!saved) return null;
      const { teams, coaches = [], season, kinds, origins, club_events: club, view } = saved;
      const { clashes = false, other_halls: otherHalls = false } = saved;
      const filter = { teams, coaches, season, kinds, origins, club, clashes, otherHalls };
      return { filter, view };
    },

    /** Takes the place of what was saved; null clears it. */
    save(shown: Shown | null): Promise<void> {
      const write = async () => {
        const saved = shown && toSaved(shown);
        if (await loggedIn()) await client.writeModule(moduleId, "PUT", path, saved);
        else if (saved) storage().setItem(tileId, JSON.stringify(saved));
        else storage().removeItem(tileId);
      };
      // Also after one that failed
      return (saving = saving.then(write, write));
    },
  };

  /** The browser's, unless it is missing or is not a filter. */
  function fromBrowser(): Saved | null {
    try {
      const saved = JSON.parse(storage().getItem(tileId) ?? "null") as Saved | null;
      const whole =
        saved &&
        [saved.teams, saved.kinds, saved.origins, saved.coaches ?? []].every(Array.isArray) &&
        typeof saved.season === "string" &&
        typeof saved.club_events === "boolean" &&
        views.includes(saved.view);
      return whole ? saved : null;
    } catch {
      return null;
    }
  }
}
