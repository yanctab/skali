import type { Panel, PanelTile, TileState } from "@skali/client";
import { describe, expect, test } from "vitest";
import { panelCards, type Session } from "./cards";

function tile(id: string, state: TileState, overrides: Partial<PanelTile> = {}): PanelTile {
  return {
    id,
    module: id,
    title: id,
    description: "",
    icon: "hand",
    route: `/${id}`,
    state,
    enabled: true,
    ...overrides,
  };
}

function cards(panel: Panel, session: Session = null) {
  return panelCards({ panel, session, options: {} }).flatMap((group) => group.cards);
}

const visitor: Session = null;
const member: Session = { email: "kim@club.example" };

describe.each([
  ["a visitor", visitor],
  ["a member", member],
])("for %s", (_, session) => {
  test("an available card opens the tile's route", () => {
    const [card] = cards({ tiles: [tile("news", "available")] }, session);

    expect(card).toMatchObject({ clickable: true, target: "/news" });
  });

  test("a login-required card leads to login and back to the tile's route", () => {
    const [card] = cards({ tiles: [tile("news", "login_required")] }, session);

    expect(card).toMatchObject({ clickable: true, target: "/login?next=%2Fnews" });
  });

  test("a not-permitted card is shown but cannot be opened", () => {
    const [card] = cards({ tiles: [tile("news", "not_permitted")] }, session);

    expect(card).toMatchObject({ label: "news", clickable: false, target: null });
  });
});

test("an unknown icon name gives the fallback icon", () => {
  const icons = cards({
    tiles: [
      tile("news", "available", { icon: "calendar-days" }),
      tile("chat", "available", { icon: "no-such-icon" }),
    ],
  }).map((card) => card.icon);

  expect(icons).toEqual(["calendar-days", "square"]);
});

test("cards keep the server's order", () => {
  const ids = cards({
    tiles: [tile("b", "not_permitted"), tile("c", "available"), tile("a", "login_required")],
  }).map((card) => card.id);

  expect(ids).toEqual(["b", "c", "a"]);
});

test("one unnamed group holds all cards", () => {
  const panel = { tiles: [tile("news", "available"), tile("chat", "not_permitted")] };

  const groups = panelCards({ panel, session: null, options: {} });

  expect(groups).toEqual([{ name: null, cards: cards(panel) }]);
});
