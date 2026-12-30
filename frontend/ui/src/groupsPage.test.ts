import { ApiError, type AdminTile, Group, UserSummary } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { GroupItem, GroupsPage } from "./GroupsPage";
import { SessionProvider } from "./session";
import { groupRefusal } from "./groupRefusals";
import { groupsTexts } from "./texts/groups";
import { tileRefusal } from "./tileRefusals";

const ann: UserSummary & { email: string } = {
  id: 1,
  email: "ann@club.example",
  display_name: "Ann Example",
  status: "active",
  is_admin: false,
  groups: ["board"],
  scoped_roles: [],
  created_at: "2026-03-12T12:00:00Z",
  has_password: false,
  last_login_at: null,
};

const bo: UserSummary & { email: string } = { ...ann, id: 2, email: "bo@club.example", groups: [] };

const open: AdminTile = {
  id: "hello",
  module: "hello",
  title: "Hello",
  enabled: false,
  rule: { kind: "public" },
  grants: ["public"],
  permission: "hello.access",
  on_panel: false,
};

const own: AdminTile = { ...open, id: "news", title: "News", grants: ["logged_in"] };

const board: Group = { name: "board", title: "The Board", members: [1], tiles: [] };
const empty: Group = { name: "coaches", title: "Coaches", members: [], tiles: [] };

const unchanged = async () => undefined;

const render = (element: ReactElement) =>
  renderToStaticMarkup(h(SessionProvider, null, h(MemoryRouter, null, element)));

const item = (group: Group, users: UserSummary[] | null, tiles: AdminTile[] | null) =>
  render(h(GroupItem, { group, users, tiles, onChanged: unchanged, onGone: () => undefined }));

describe("the Groups page", () => {
  it("is written from its text files in the chosen language, names and titles as written", () => {
    setLanguage("sv");
    try {
      const html =
        render(h(GroupsPage)) +
        item(board, [ann, bo], [open, own]) +
        item(empty, [], []) +
        item(empty, null, null);
      // What a change asks or says comes only after a click or an answer
      const shown = [
        groupsTexts.title,
        groupsTexts.lead,
        groupsTexts.createHeading,
        groupsTexts.name,
        groupsTexts.titleOptional,
        groupsTexts.create,
        groupsTexts.memberCount(1),
        groupsTexts.memberCount(0),
        groupsTexts.actionsFor(board.name),
        groupsTexts.rename,
        groupsTexts.delete,
        groupsTexts.members,
        groupsTexts.usersLoadFailed,
        groupsTexts.noMembers,
        groupsTexts.membersOf(board.name),
        groupsTexts.removeMember(ann.email),
        groupsTexts.remove,
        groupsTexts.addMember,
        groupsTexts.chooseUser,
        groupsTexts.add,
        groupsTexts.tiles,
        groupsTexts.tilesLoadFailed,
        groupsTexts.noTiles,
        groupsTexts.tilesLegend(board.title),
        groupsTexts.switchedOff,
        groupsTexts.openToPublic,
        groupsTexts.openToLoggedIn,
        groupsTexts.notOnPanel,
      ];
      expect(shown.filter((text) => !html.includes(text))).toEqual([]);
      for (const written of [ann.display_name, ann.email, board.title, board.name, open.title]) {
        expect(html).toContain(written);
      }
    } finally {
      setLanguage("en");
    }
  });

  it("has no Tile access link", () => {
    const router = h(MemoryRouter, null, h(GroupsPage));
    const markup = renderToStaticMarkup(h(SessionProvider, null, router));
    expect(markup).not.toContain("Tile access");
  });

  it("says why something was refused in the chosen language, the server's code as written", () => {
    setLanguage("sv");
    try {
      const refused = (status: number, reason?: string) => new ApiError(status, reason ?? null);
      const group = (status: number, reason?: string) =>
        groupRefusal(refused(status, reason), "otherwise");
      const tile = (status: number, reason?: string) => tileRefusal(refused(status, reason));
      expect([
        group(404),
        group(400, "invalid_name"),
        group(400, "reserved_name"),
        group(409, "name_taken"),
        group(403, "forbidden"),
        group(403, "cross_site"),
        group(400, "new_code"),
        tile(404),
        tile(400, "tile_not_public"),
        tile(403, "forbidden"),
        tile(403, "cross_site"),
        tile(500),
      ]).toEqual([
        groupsTexts.groupGone,
        groupsTexts.invalidName,
        groupsTexts.reservedName,
        groupsTexts.nameTaken,
        groupsTexts.forbidden,
        groupsTexts.crossSite,
        groupsTexts.refused("new_code"),
        groupsTexts.tileGone,
        groupsTexts.tileNotPublic,
        groupsTexts.tilesForbidden,
        groupsTexts.crossSite,
        groupsTexts.tileFailed,
      ]);
      expect(groupsTexts.refused("new_code")).toContain("new_code");
    } finally {
      setLanguage("en");
    }
  });
});

it("quotes the group's name in Swedish as the other questions do", () => {
  setLanguage("sv");
  try {
    expect(groupsTexts.deleteQuestion("The Board")).toContain("”The Board”");
  } finally {
    setLanguage("en");
  }
});
