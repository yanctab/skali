// What the panel's grid draws, from what the server says about the visitor.

import type { AdminTile, Panel, PanelTile, TileNote, TileState } from "@skali/client";
import type { IconName } from "lucide-react/dynamic";
import { iconNames } from "virtual:skali-icon-names";
import { loginAddress } from "./returnAddress";
import { panelTexts } from "./texts/panel";

/** Who looks at the panel; null for a visitor. */
export type Session = { email: string } | null;

export interface CardOptions {
  /** The admin's edit view: cards are selected, not opened. */
  edit: boolean;
  /** The access badges by tile id, drawn in the edit view only. */
  badges?: Map<string, string | null>;
}

/** `switched_off` is a card of the edit view only. */
export type CardState = TileState | "switched_off";

/** What happens when the card is chosen, or why nothing does. */
export type CardSign = "open" | "login" | "locked" | "off";

export interface Card {
  id: string;
  label: string;
  /** Empty when the tile has none. */
  description: string;
  state: CardState;
  /** Null for a card that leads nowhere and nothing stands in the way. */
  sign: CardSign | null;
  /** A Lucide icon that exists; null when the card has none. */
  icon: IconName | null;
  /** Where the card leads; null when it leads nowhere. */
  target: string | null;
  clickable: boolean;
  /** Drawn faded. */
  greyedOut: boolean;
  selectable: boolean;
  /** Who has access, in the edit view; null when there is nothing to say. */
  badge: string | null;
  /** What the tile says about itself; not drawn in the edit view. */
  note: TileNote | null;
}

const icons = new Set<string>(iconNames);

/** The tile's icon; null when it names none, or one Lucide does not have. */
function icon(name: string | null): IconName | null {
  return name !== null && icons.has(name) ? (name as IconName) : null;
}

export interface CardGroup {
  /** Null for the group without a heading. */
  name: string | null;
  cards: Card[];
}

/**
 * The broadest access to a tile, as its badge says it; null for a switched-off
 * tile, whose card says that itself.
 */
export function accessBadge(
  { enabled, grants }: Pick<AdminTile, "enabled" | "grants">,
  groupTitles: Map<string, string>,
): string | null {
  if (!enabled) return null;
  if (grants.includes("public")) return panelTexts.public;
  if (grants.includes("logged_in")) return panelTexts.everyone;
  const titles: string[] = [];
  let users = 0;
  for (const grant of grants) {
    if (typeof grant !== "object") continue;
    if ("group" in grant) titles.push(groupTitles.get(grant.group) ?? grant.group);
    else users++;
  }
  const parts = [];
  if (titles.length > 0) {
    const more = titles.length > 2 ? ` +${titles.length - 2}` : "";
    parts.push(titles.slice(0, 2).join(", ") + more);
  }
  if (users > 0) parts.push(panelTexts.userCount(users));
  return parts.join(" · ") || panelTexts.adminsOnly;
}

function target({ state, route }: PanelTile): string | null {
  if (state === "login_required") {
    // Without a page of its own, login leads back to the panel
    return loginAddress(route ?? "/");
  }
  return state === "available" ? route : null;
}

function sign(state: CardState, { route }: PanelTile): CardSign | null {
  switch (state) {
    case "available":
      return route === null ? null : "open";
    case "login_required":
      return "login";
    case "not_permitted":
      return "locked";
    case "switched_off":
      return "off";
  }
}

function card(tile: PanelTile, { edit, badges }: CardOptions): Card {
  const state = edit && !tile.enabled ? "switched_off" : tile.state;
  const to = edit ? null : target(tile);
  return {
    id: tile.id,
    label: tile.title,
    description: tile.description,
    state,
    sign: sign(state, tile),
    icon: icon(tile.icon),
    target: to,
    clickable: to !== null,
    greyedOut: state === "not_permitted" || state === "switched_off",
    selectable: edit,
    badge: (edit && badges?.get(tile.id)) || null,
    note: edit ? null : tile.note,
  };
}

/**
 * The groups of cards to draw, in the server's order. A tile without a page is
 * drawn in the edit view only, where its access is set.
 */
export function panelCards({
  panel,
  options,
}: {
  panel: Panel;
  session: Session;
  options: CardOptions;
}): CardGroup[] {
  const drawn = ({ route }: PanelTile) => options.edit || route !== null;
  return panel.sections
    .map(({ title, tiles }) => ({
      name: title,
      cards: tiles.filter(drawn).map((tile) => card(tile, options)),
    }))
    .filter((group) => group.cards.length > 0);
}
