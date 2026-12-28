import type { Grant, Panel, PanelTile, TileState } from "@skali/client";
import { describe, expect, it, test } from "vitest";
import { accessBadge, panelCards, type Session } from "./cards";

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
    section: null,
    note: null,
    ...overrides,
  };
}

const texts = { name: null, label: null, heading: null, description: null, show_welcome: true };

/** A panel whose tiles are all in the leading group. */
function unsectioned(...tiles: PanelTile[]): Panel {
  return { admin: false, ...texts, sections: [{ id: null, title: null, tiles }] };
}

function cards(panel: Panel, session: Session = null) {
  return panelCards({ panel, session, options: { edit: false } }).flatMap((group) => group.cards);
}

const visitor: Session = null;
const member: Session = { email: "kim@club.example" };

describe.each([
  ["a visitor", visitor],
  ["a member", member],
])("for %s", (_, session) => {
  test("an available card opens the tile's route", () => {
    const [card] = cards(unsectioned(tile("news", "available")), session);

    expect(card).toMatchObject({ clickable: true, target: "/news" });
  });

  test("a login-required card leads to login and back to the tile's route", () => {
    const [card] = cards(unsectioned(tile("news", "login_required")), session);

    expect(card).toMatchObject({ clickable: true, target: "/login?next=%2Fnews" });
  });

  test("a not-permitted card is shown but cannot be opened", () => {
    const [card] = cards(unsectioned(tile("news", "not_permitted")), session);

    expect(card).toMatchObject({ label: "news", clickable: false, target: null });
  });
});

test("a missing or unknown icon name gives no icon, and a known one is kept", () => {
  const icons = cards(
    unsectioned(
      tile("news", "available", { icon: "calendar-days" }),
      tile("chat", "available", { icon: "no-such-icon" }),
      tile("files", "available", { icon: null }),
    ),
  ).map((card) => card.icon);

  expect(icons).toEqual(["calendar-days", null, null]);
});

test("a card carries the tile's description", () => {
  const [card] = cards(unsectioned(tile("news", "available", { description: "What is new" })));

  expect(card.description).toBe("What is new");
});

test("cards keep the server's order", () => {
  const ids = cards(
    unsectioned(tile("b", "not_permitted"), tile("c", "available"), tile("a", "login_required")),
  ).map((card) => card.id);

  expect(ids).toEqual(["b", "c", "a"]);
});

test("each section of the server is a group, the leading one unnamed", () => {
  const leading = [tile("news", "available")];
  const ai = [tile("chat", "not_permitted", { section: 1 })];
  const panel = {
    admin: false,
    ...texts,
    sections: [
      { id: null, title: null, tiles: leading },
      { id: 1, title: "AI", tiles: ai },
    ],
  };

  const groups = panelCards({ panel, session: null, options: { edit: false } });

  expect(groups).toEqual([
    { name: null, cards: cards(unsectioned(...leading)) },
    { name: "AI", cards: cards(unsectioned(...ai)) },
  ]);
});

test("in edit view a switched-off card is greyed out, selectable and not openable", () => {
  const panel = unsectioned(tile("news", "available", { enabled: false }));

  const [group] = panelCards({ panel, session: member, options: { edit: true } });

  expect(group.cards[0]).toMatchObject({
    state: "switched_off",
    greyedOut: true,
    selectable: true,
    clickable: false,
    target: null,
  });
});

test("in edit view every card is a button that cannot be opened", () => {
  const panel = unsectioned(
    tile("news", "available"),
    tile("chat", "not_permitted"),
    tile("files", "available", { enabled: false }),
  );

  const [group] = panelCards({ panel, session: member, options: { edit: true } });

  const onlySelectable = { selectable: true, clickable: false, target: null };
  expect(group.cards).toMatchObject([onlySelectable, onlySelectable, onlySelectable]);
  expect(group.cards.map((card) => card.state === "switched_off")).toEqual([false, false, true]);
});

test("outside the edit view a tile without a page is not drawn, nor a section it leaves empty", () => {
  const panel = {
    admin: true,
    ...texts,
    sections: [
      { id: null, title: null, tiles: [tile("news", "available")] },
      { id: 1, title: "Access", tiles: [tile("library", "available", { route: null })] },
    ],
  };

  const groups = panelCards({ panel, session: member, options: { edit: false } });

  expect(groups.map((group) => group.cards.map((card) => card.id))).toEqual([["news"]]);
});

test("in the edit view a tile without a page is drawn and selectable", () => {
  const panel = unsectioned(tile("library", "available", { route: null }));

  const [group] = panelCards({ panel, session: member, options: { edit: true } });

  expect(group.cards).toMatchObject([{ id: "library", selectable: true }]);
});

describe("the access badge", () => {
  const badge = (grants: Grant[], enabled = true) => accessBadge({ enabled, grants }, new Map());

  it.each<[string, Grant[], string]>([
    ["the public", ["logged_in", { user: 1 }, "public"], "Public"],
    ["everyone", [{ user: 1 }, "logged_in"], "Everyone"],
    ["one user", [{ user: 1 }], "1 user"],
    ["several users", [{ user: 1 }, { user: 2 }, { user: 3 }], "3 users"],
    ["no grants", [], "Admins only"],
  ])("names the broadest access: %s", (_, grants, text) => {
    expect(badge(grants)).toBe(text);
  });

  it("says nothing for a switched-off tile, whose card already says it", () => {
    expect(badge(["public"], false)).toBeNull();
  });

  const badges = new Map([["news", "Everyone"]]);
  const badgeOfCard = (edit: boolean) =>
    panelCards({
      panel: unsectioned(tile("news", "available")),
      session: member,
      options: { edit, badges },
    })[0].cards[0].badge;

  it("is on the card in edit view", () => {
    expect(badgeOfCard(true)).toBe("Everyone");
  });

  it("is not on the card outside edit view", () => {
    expect(badgeOfCard(false)).toBeNull();
  });
});

describe("the access badge for groups", () => {
  const titles = new Map([
    ["coaches", "Coaches"],
    ["parents", "Parents"],
    ["board", "Board"],
  ]);
  const badge = (...grants: Grant[]) => accessBadge({ enabled: true, grants }, titles);
  const [coaches, parents, board] = ["coaches", "parents", "board"].map((group) => ({ group }));

  it("shows the group titles", () => {
    expect(badge(coaches, parents)).toBe("Coaches, Parents");
  });

  it("shows two titles at most, then how many more", () => {
    expect(badge(coaches, parents, board)).toBe("Coaches, Parents +1");
  });

  it("shows groups and users together", () => {
    expect(badge(coaches, { user: 1 }, parents, board, { user: 2 }, { user: 3 })).toBe(
      "Coaches, Parents +1 · 3 users",
    );
  });

  it("falls back to the name of a group without a known title", () => {
    expect(badge({ group: "referees" })).toBe("referees");
  });
});

it("carries a tile's note to its card, and leaves the edit view its access badge", () => {
  const note = { text: "Held", tone: "attention" } as const;
  const panel = unsectioned(tile("post", "available", { note }));
  const options = { edit: true, badges: new Map([["post", "Everyone"]]) };
  const edited = panelCards({ panel, session: member, options })[0]?.cards[0];

  expect([cards(panel, member)[0]?.note, edited?.note, edited?.badge]).toEqual([
    note,
    null,
    "Everyone",
  ]);
});
