import type { TilePageProps } from "@skali/kit";
import { noFilter, type Filter, type Kind, type Origin, type OwnLink } from "./query";
import { views, type View } from "./view";

/** What of a calendar page is found again. The date is not: a page opens on today. */
export interface Shown {
  filter: Filter;
  view: View;
}

/**
 * What a reset leaves of a filter, and what is then saved: the own links stay,
 * as they say who the reader is and narrow nothing. Without any, nothing is
 * saved.
 */
export function afterReset(filter: Filter, view: View): { filter: Filter; saved: Shown | null } {
  const left = { ...noFilter, links: filter.links };
  return { filter: left, saved: left.links.length > 0 ? { filter: left, view } : null };
}

/**
 * The saves of a calendar page, which says when one fails and until one works. A caller with words
 * of its own for that passes `quiet`.
 */
export function reportedSaves(
  calendar: { save(shown: Shown | null): Promise<void> },
  report: (unsaved: boolean) => void,
) {
  return {
    /** Never rejects: true when it is saved. */
    save(shown: Shown | null, quiet = false): Promise<boolean> {
      return calendar.save(shown).then(
        () => {
          report(false);
          return true;
        },
        () => {
          if (!quiet) report(true);
          return false;
        },
      );
    },
  };
}

/** How it is written, on the server and in the browser alike. */
interface Saved {
  teams: string[];
  /** This and the two boxes are missing where nothing was picked or ticked. */
  coaches?: string[];
  clashes?: boolean;
  other_halls?: boolean;
  requests?: boolean;
  season: string;
  kinds: Kind[];
  origins: Origin[];
  club_events: boolean;
  view: View;
  /** Missing where there are none. */
  links?: OwnLink[];
}

function toSaved({ filter, view }: Shown): Saved {
  const { club, otherHalls, links, ...kept } = filter;
  const saved = { ...kept, other_halls: otherHalls, club_events: club, view };
  return links.length > 0 ? { ...saved, links } : saved;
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
  // An answer that failed is not kept, so that a later save asks again
  const loggedIn = async () => {
    user ??= client.me().catch((error: unknown) => {
      user = undefined;
      throw error;
    });
    return (await user) !== null;
  };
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
      const { clashes = false, other_halls: otherHalls = false, links = [] } = saved;
      const ticked = saved.requests ? { requests: true } : {};
      const boxes = { clashes, otherHalls, ...ticked };
      const filter = { teams, coaches, season, kinds, origins, club, ...boxes, links };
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
        views.includes(saved.view) &&
        Array.isArray(saved.links ?? []) &&
        (saved.links ?? []).every(
          (link) => typeof link?.coach === "string" && typeof link.team === "string",
        );
      return whole ? saved : null;
    } catch {
      return null;
    }
  }
}
