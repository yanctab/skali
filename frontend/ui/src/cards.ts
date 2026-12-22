// What the panel's grid draws, from what the server says about the visitor.

import type { Panel, PanelTile, TileState } from "@skali/client";
import type { IconName } from "lucide-react/dynamic";
import { iconNames } from "virtual:skali-icon-names";
import { loginAddress } from "./returnAddress";

/** Who looks at the panel; null for a visitor. */
export type Session = { email: string } | null;

export interface CardOptions {
  /** The admin's edit view: cards are selected, not opened. */
  edit: boolean;
}

/** `switched_off` is a card of the edit view only. */
export type CardState = TileState | "switched_off";

export interface Card {
  id: string;
  label: string;
  /** Empty when the tile has none. */
  description: string;
  state: CardState;
  /** A Lucide icon that exists; null when the card has none. */
  icon: IconName | null;
  /** Where the card leads; null when it leads nowhere. */
  target: string | null;
  clickable: boolean;
  /** Drawn faded. */
  greyedOut: boolean;
  selectable: boolean;
}

const icons = new Set<string>(iconNames);

/** The tile's icon; null when it names none, or one Lucide does not have. */
function icon(name: string | null): IconName | null {
  return name !== null && icons.has(name) ? (name as IconName) : null;
}

export interface CardGroup {
  /** The section's id; titles need not be unique. */
  id: number | null;
  /** Null for the group without a heading. */
  name: string | null;
  cards: Card[];
}

function target({ state, route }: PanelTile): string | null {
  if (route === null || state === "not_permitted") {
    return null;
  }
  return state === "available" ? route : loginAddress(route);
}

function card(tile: PanelTile, { edit }: CardOptions): Card {
  const state = edit && !tile.enabled ? "switched_off" : tile.state;
  const to = edit ? null : target(tile);
  return {
    id: tile.id,
    label: tile.title,
    description: tile.description,
    state,
    icon: icon(tile.icon),
    target: to,
    clickable: to !== null,
    greyedOut: edit ? state === "switched_off" : to === null,
    selectable: edit,
  };
}

/** The groups of cards to draw, in the server's order. */
export function panelCards({
  panel,
  options,
}: {
  panel: Panel;
  session: Session;
  options: CardOptions;
}): CardGroup[] {
  return panel.sections.map(({ id, title, tiles }) => ({
    id,
    name: title,
    cards: tiles.map((tile) => card(tile, options)),
  }));
}
