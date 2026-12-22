// What the panel's grid draws, from what the server says about the visitor.

import type { Panel, PanelTile, TileState } from "@skali/client";
import { iconNames, type IconName } from "lucide-react/dynamic";

/** Who looks at the panel. There is no login in the frontend yet, so only visitors. */
export type Session = { email: string } | null;

/** Nothing to choose yet. */
export type CardOptions = Record<string, never>;

export interface Card {
  id: string;
  label: string;
  state: TileState;
  /** A Lucide icon that exists. */
  icon: IconName;
  /** Where the card leads; null when it leads nowhere. */
  target: string | null;
  clickable: boolean;
}

const icons = new Set<string>(iconNames);

/** The tile's icon, or the server's default one when Lucide has no such name. */
function icon(name: string): IconName {
  return icons.has(name) ? (name as IconName) : "square";
}

export interface CardGroup {
  /** Null for the group without a heading, the only one so far. */
  name: string | null;
  cards: Card[];
}

function target({ state, route }: PanelTile): string | null {
  if (route === null || state === "not_permitted") {
    return null;
  }
  return state === "available" ? route : `/login?next=${encodeURIComponent(route)}`;
}

function card(tile: PanelTile): Card {
  const to = target(tile);
  return {
    id: tile.id,
    label: tile.title,
    state: tile.state,
    icon: icon(tile.icon),
    target: to,
    clickable: to !== null,
  };
}

/** The groups of cards to draw, in the server's order. */
export function panelCards({
  panel,
}: {
  panel: Panel;
  session: Session;
  options: CardOptions;
}): CardGroup[] {
  return [{ name: null, cards: panel.tiles.map(card) }];
}
