import { ApiError, type Group, type UserSummary } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { SessionProvider } from "./session";
import { SetupLink } from "./SetupLink";
import { usersTexts } from "./texts/users";
import { userRefusal } from "./userRefusals";
import { UserItem, UsersPage } from "./UsersPage";

const groups: Group[] = [{ name: "board", title: "Board", members: [1], tiles: [] }];

const ann: UserSummary & { email: string } = {
  id: 1,
  email: "ann@club.example",
  display_name: "Ann Example",
  status: "active",
  is_admin: true,
  groups: ["board"],
  scoped_roles: [],
  created_at: "2026-03-12T12:00:00Z",
  has_password: false,
  last_login_at: null,
};

const bo: UserSummary & { email: string } = {
  ...ann,
  id: 2,
  email: "bo@club.example",
  display_name: "Bo Example",
  status: "disabled",
  is_admin: false,
  groups: [],
};

const nothing = () => undefined;
const unchanged = async () => undefined;

const render = (element: ReactElement) =>
  renderToStaticMarkup(h(SessionProvider, null, h(MemoryRouter, null, element)));

const item = (user: UserSummary) =>
  render(
    h(UserItem, {
      user,
      groups,
      onChanged: unchanged,
      onGone: nothing,
      onLink: nothing,
      onDeleted: nothing,
    }),
  );

describe("the Users page", () => {
  it("is written from its text files in the chosen language, names and titles as written", () => {
    setLanguage("sv");
    try {
      const page = render(h(UsersPage));
      const link = "https://club.example/setup/abc";
      const made = render(h(SetupLink, { email: ann.email, link, onDismiss: nothing }));
      const html = page + made + item(ann) + item(bo);
      // What a change asks or says comes only after a click, and the tiles after an answer
      const shown = [
        usersTexts.title,
        usersTexts.lead,
        usersTexts.search,
        usersTexts.status,
        usersTexts.allStatuses,
        usersTexts.invited,
        usersTexts.active,
        usersTexts.disabled,
        usersTexts.inviteHeading,
        usersTexts.name,
        usersTexts.nameHint,
        usersTexts.emailOptional,
        usersTexts.addHint,
        usersTexts.register,
        usersTexts.setupLink(ann.email),
        usersTexts.setupLinkNote,
        usersTexts.dismissLink(ann.email),
        usersTexts.dismiss,
        usersTexts.admin,
        usersTexts.groups,
        usersTexts.noGroup,
        usersTexts.lastLogin(usersTexts.never),
        usersTexts.actionsFor(ann.email),
        usersTexts.passwordLink,
        usersTexts.disable,
        usersTexts.reEnable,
        usersTexts.logOutEverywhere,
        usersTexts.unmakeAdmin,
        usersTexts.makeAdmin,
        usersTexts.delete,
        usersTexts.manageGroups,
        usersTexts.inNoGroup,
        usersTexts.groupsOf(ann.email),
        usersTexts.removeFromGroup(ann.email, "board"),
        usersTexts.remove,
        usersTexts.addToGroup,
        usersTexts.chooseGroup,
        usersTexts.add,
        usersTexts.manageTiles,
        usersTexts.tilesLoading,
      ];
      expect(shown.filter((text) => !html.includes(text))).toEqual([]);
      for (const written of [ann.display_name, ann.email, ">Board<"]) {
        expect(html).toContain(written);
      }
    } finally {
      setLanguage("en");
    }
  });

  it("says why something was refused in the chosen language, the server's code as written", () => {
    setLanguage("sv");
    try {
      const refusal = (status: number, reason?: string) =>
        userRefusal(new ApiError(status, reason ?? null), "otherwise");
      expect([
        refusal(404),
        refusal(409, "email_taken"),
        refusal(409, "last_admin"),
        refusal(409, "own_account"),
        refusal(403, "forbidden"),
        refusal(403, "cross_site"),
        refusal(400, "new_code"),
      ]).toEqual([
        usersTexts.userGone,
        usersTexts.emailTaken,
        usersTexts.lastAdmin,
        usersTexts.ownAccount,
        usersTexts.forbidden,
        usersTexts.crossSite,
        usersTexts.refused("new_code"),
      ]);
      expect(usersTexts.refused("new_code")).toContain("new_code");
    } finally {
      setLanguage("en");
    }
  });
});
