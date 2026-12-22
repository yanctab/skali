// What the panel's grid draws, from what the server says about the visitor.

import type { Panel, PanelTile, TileState } from "@skali/client";

/** Who looks at the panel. There is no login in the frontend yet, so only visitors. */
export type Session = { email: string } | null;

/** Nothing to choose yet. */
export type CardOptions = Record<string, never>;

export interface Card {
  id: string;
  label: string;
  state: TileState;
  /** Where the card leads; null when it leads nowhere. */
  target: string | null;
  clickable: boolean;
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
    target: to,
    clickable: to !== null,
  };
}

export function panelCards({ panel }: { panel: Panel; session: Session; options: CardOptions }) {
  return panel.tiles.map(card);
}
