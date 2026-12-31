import { Menu } from "@skali/kit";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter, NavLink } from "react-router";
import { describe, expect, it } from "vitest";
import type {
  AdminTile,
  Grant,
  Group,
  PanelTile,
  TileState,
  User,
  UserSummary,
} from "@skali/client";
import { backLink } from "./backLink";
import { MenuBar } from "./MenuBar";
import { accessBadge, panelCards } from "./cards";
import { AdminTop, GridCard, PanelUnread, PanelUnreadAgain } from "./PanelPage";
import { themeFirst } from "./themeFirst";
import { TileEditBox, TileSettings } from "./TileEditBox";
import { userMenu } from "./userMenu";

/** What people have written, and names from the server, which no language changes. */
const written = [
  "Ann Berg",
  "AB",
  "Example Club",
  "News",
  "What happens",
  "Held",
  "Coaches",
  "Kim Sample",
  "kim@example.org",
];

/** A name, and a word that Swedish writes as English does. */
const same = ["MCP", "Panel"];

/** What a person reads or hears in the markup: its texts and the texts in its attributes. */
const words = (markup: string) =>
  [...markup.matchAll(/>([^<]+)<| (?:alt|aria-label|placeholder|title)="([^"]+)"/g)]
    .map((found) => (found[1] ?? found[2]).trim())
    .filter((text) => /\p{L}/u.test(text));

function inLanguage<T>(language: string, ask: () => T): T {
  setLanguage(language);
  try {
    return ask();
  } finally {
    setLanguage("en");
  }
}

const markup = (element: () => ReactElement) =>
  renderToStaticMarkup(h(MemoryRouter, null, element()));

/** The words that are the same in Swedish as in English, and are nobody's own. */
function english(element: () => ReactElement): string[] {
  const shown = (language: string) => inLanguage(language, () => words(markup(element)));
  const inEnglish = shown("en");
  return shown("sv").filter(
    (text) => inEnglish.includes(text) && ![...written, ...same].includes(text),
  );
}

const nothing = () => undefined;

describe("the menu and the way back in the chosen language", () => {
  it.each([false, true])("leaves no English text in the admin's menu, editing %s", (editing) => {
    const menu = () =>
      h(Menu, {
        label: "Ann Berg",
        address: "a",
        link: NavLink,
        groups: userMenu("admin", { editing, editPanel: nothing, logOut: nothing }),
      });
    expect(english(menu)).toEqual([]);
  });

  const bar = () =>
    h(MenuBar, {
      name: "Example Club",
      back: backLink({ user: { display_name: "Ann Berg" } as User, visitor: false }, "/account"),
      login: "/login",
    });

  it("leaves no English text in the bar with the way back and the way to log in", () => {
    expect(english(bar)).toEqual([]);
  });

  it("shows the organization's name as written", () => {
    expect(inLanguage("sv", () => words(markup(bar)))).toContain("Example Club");
  });
});

const tile = (state: TileState, enabled = true): PanelTile => ({
  id: "news",
  module: "news",
  title: "News",
  description: "What happens",
  route: "/news",
  icon: null,
  state,
  enabled,
  section: null,
  note: { text: "Held", tone: "attention" },
});

const card = (of: PanelTile, edit = false) => {
  const [group] = panelCards({
    panel: {
      admin: edit,
      name: null,
      label: null,
      heading: null,
      description: null,
      show_welcome: false,
      sections: [{ id: null, title: null, tiles: [of] }],
    },
    session: null,
    options: { edit },
  });
  return h(GridCard, { card: group.cards[0], selected: false, onSelect: nothing });
};

describe("the panel in the chosen language", () => {
  it.each([
    ["a tile that needs a login", () => card(tile("login_required"))],
    ["a tile that is not permitted", () => card(tile("not_permitted"))],
    ["a switched-off tile in the edit view", () => card(tile("available", false), true)],
    [
      "the note that this is an admin's view",
      () => h(AdminTop, { editing: false, onDone: nothing }),
    ],
    [
      "the editing bar when access could not be read",
      () => h(AdminTop, { editing: true, unread: true, onDone: nothing }),
    ],
  ])("leaves no English text in %s", (_, element) => {
    expect(english(element)).toEqual([]);
  });

  it("shows a tile's title, description and note as written", () => {
    const shown = inLanguage("sv", () => words(markup(() => card(tile("not_permitted")))));
    expect(shown).toEqual(expect.arrayContaining(["News", "What happens", "Held"]));
  });
});

describe("the access badge in the chosen language", () => {
  const titles = new Map([["coaches", "Coaches"]]);
  const badge =
    (...grants: Grant[]) =>
    () =>
      h("p", null, accessBadge({ enabled: true, grants }, titles));

  it.each([
    ["the public", badge("public")],
    ["everyone", badge("logged_in")],
    ["admins only", badge()],
    ["one user", badge({ user: 1 })],
    ["several users", badge({ user: 1 }, { user: 2 })],
  ])("leaves no English text for %s", (_, element) => {
    expect(english(element)).toEqual([]);
  });

  it("counts the users in the language and keeps a group's title as written", () => {
    const shown = inLanguage("sv", () =>
      accessBadge(
        { enabled: true, grants: [{ group: "coaches" }, { user: 1 }, { user: 2 }] },
        titles,
      ),
    );
    expect(shown).toMatch(/^Coaches · 2 (?!users)/);
  });
});

describe("a panel that cannot be loaded, in the chosen language", () => {
  const page = () => h(PanelUnread);

  it("leaves no English text on the page shown instead", () => {
    expect(english(page)).toEqual([]);
  });

  it("leaves no English text in what the edit view says", () => {
    expect(english(() => h(PanelUnreadAgain))).toEqual([]);
  });

  it("is in the start page's language when the server cannot be asked", async () => {
    let drawn = "";
    const app = { draw: () => void (drawn = markup(page)) };
    await themeFirst(
      { lang: "sv" },
      () => Promise.reject(new Error("no server")),
      nothing,
      async () => app,
    );
    setLanguage("en");
    expect(words(drawn)).not.toEqual(words(markup(page)));
  });
});

const user = (id: number, status: UserSummary["status"]) =>
  ({ id, display_name: "Kim Sample", email: "kim@example.org", status }) as UserSummary;

const settings = (over: {
  enabled?: boolean;
  grants?: Grant[];
  groups?: Group[] | null;
  users?: UserSummary[] | null;
  wanted?: string;
}) => {
  const { enabled = true, grants = [], groups = [], users = [], wanted = "" } = over;
  const tile = { id: "news", title: "News", enabled, grants, rule: { kind: "public" } };
  return () =>
    h(TileSettings, {
      tile: tile as unknown as AdminTile,
      groups,
      users,
      wanted,
      waiting: false,
      onWanted: nothing,
      onSet: async () => true,
      onSwitch: nothing,
    });
};

const coaches = { name: "coaches", title: "Coaches" } as Group;
const many = [3, 4, 5, 6, 7, 8, 10, 11, 12, 13].map((id) =>
  user(id, (["registered", "invited", "disabled"] as const)[id % 3]),
);

describe("the edit box in the chosen language", () => {
  it.each([
    [
      "with groups, granted users and matching users",
      settings({
        grants: [{ user: 1 }, { user: 2 }, { user: 99 }],
        groups: [coaches],
        users: [user(1, "disabled"), user(2, "invited"), ...many],
        wanted: "kim",
      }),
    ],
    ["of a switched-off tile without a grant", settings({ enabled: false, wanted: "nobody" })],
    ["of a tile open to the public", settings({ grants: ["public"] })],
    [
      "when groups and users could not be read",
      settings({ grants: [{ user: 1 }], groups: null, users: null }),
    ],
    [
      "before anything is read",
      () =>
        h(TileEditBox, {
          id: "news",
          title: "News",
          anchor: { current: null },
          changes: 0,
          onChanged: nothing,
          onGone: nothing,
          onClose: nothing,
        }),
    ],
  ])("leaves no English text %s", (_, element) => {
    expect(english(element)).toEqual([]);
  });

  it("shows group titles, names and addresses as written", () => {
    const shown = inLanguage("sv", () =>
      markup(settings({ grants: [{ user: 1 }], groups: [coaches], users: [user(1, "active")] })),
    );
    expect(words(shown)).toEqual(
      expect.arrayContaining(["Coaches", "Kim Sample", "kim@example.org"]),
    );
  });
});
