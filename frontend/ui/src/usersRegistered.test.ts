import { ApiError, type Client, type Group, type UserSummary } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { addUser } from "./addUser";
import { InviteForm } from "./InviteForm";
import { SessionProvider } from "./session";
import { SetupLink } from "./SetupLink";
import { usersTexts } from "./texts/users";
import { queryUsers } from "./userQuery";
import { userRefusal } from "./userRefusals";
import { UserItem } from "./UsersPage";

const groups: Group[] = [];

const bo: UserSummary = {
  id: 2,
  email: null,
  display_name: "Bo Berg",
  status: "registered",
  is_admin: false,
  groups: [],
  scoped_roles: [],
  last_login_at: null,
};

const invited: UserSummary = { ...bo, email: "bo@club.example", status: "invited" };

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

/** Whether the page offers a button with these words. */
const offers = (html: string, label: string) => html.includes(`<span>${label}</span></button>`);

/** A server that notes what it was asked to do. */
function server() {
  const asked: unknown[] = [];
  const client = {
    registerUser: async (name: string) => {
      asked.push(["register", name]);
      return bo;
    },
    inviteUser: async (invite: { email: string; name?: string }) => {
      asked.push(["invite", invite]);
      return { user: invited, link: "https://club.example/setup#s3cret" };
    },
  } as unknown as Client;
  return { client, asked };
}

describe("adding a user", () => {
  it("registers a name without an address, which has no link", async () => {
    const { client, asked } = server();
    const link = await addUser(client, { email: "  ", name: " Bo Berg " });
    expect([asked, link]).toEqual([[["register", "Bo Berg"]], null]);
  });

  it("invites an address, and gives the link to show", async () => {
    const { client, asked } = server();
    const link = await addUser(client, { email: "bo@club.example", name: "" });
    expect([asked, link]).toEqual([
      [["invite", { email: "bo@club.example", name: undefined }]],
      { userId: 2, email: "bo@club.example", link: "https://club.example/setup#s3cret" },
    ]);
  });

  it("asks for a name, and lets the address be left out", () => {
    const form = render(h(InviteForm, { onAdded: nothing }));
    const input = (name: string) => form.match(new RegExp(`<input[^>]*name="${name}"[^>]*>`))?.[0];
    expect([input("name")?.includes("required"), input("email")?.includes("required")]).toEqual([
      true,
      false,
    ]);
    expect(offers(form, usersTexts.register)).toBe(true);
  });
});

describe("a registered user in the list", () => {
  it("is marked Registered and can be given an address or deleted, and no more", () => {
    const html = item(bo);
    expect(html).toContain(`>${usersTexts.registered}<`);
    expect(html).toContain(usersTexts.noEmail);
    expect(
      [
        usersTexts.addEmail,
        usersTexts.delete,
        usersTexts.passwordLink,
        usersTexts.disable,
        usersTexts.makeAdmin,
      ].map((label) => offers(html, label)),
    ).toEqual([true, true, false, false, false]);
    expect(html).toContain(usersTexts.actionsFor("Bo Berg"));
  });

  it("lets an invited user's address be corrected or removed, and an active one's not", () => {
    const given = (user: UserSummary) =>
      [usersTexts.changeEmail, usersTexts.removeEmail].map((label) => offers(item(user), label));
    expect([
      given(invited),
      given({ ...invited, is_admin: true }),
      given({ ...invited, status: "active" }),
    ]).toEqual([
      [true, true],
      [true, false],
      [false, false],
    ]);
  });

  it("is found by name", () => {
    const found = queryUsers([invited, bo], { search: "berg", status: "registered" });
    expect(found).toEqual([bo]);
  });

  it("is written in Swedish too", () => {
    setLanguage("sv");
    try {
      const html = item(bo);
      expect(html).toContain(">Registrerad<");
      expect(html).toContain(usersTexts.noEmail);
      expect(offers(html, "Lägg till e-postadress")).toBe(true);
    } finally {
      setLanguage("en");
    }
  });
});

describe("the link for an address just added", () => {
  const link = { email: "bo@club.example", link: "https://club.example/setup#s3cret" };

  it("says whether it was mailed too", () => {
    const shown = (mail?: "sent" | "failed" | "not_configured") => {
      const html = render(h(SetupLink, { ...link, mail, onDismiss: nothing }));
      return [
        html.includes(usersTexts.linkMailed(link.email)),
        html.includes(usersTexts.linkNotMailed),
      ];
    };
    expect([shown("sent"), shown("failed"), shown("not_configured"), shown()]).toEqual([
      [true, false],
      [false, true],
      [false, false],
      [false, false],
    ]);
  });
});

describe("a deletion that a module stopped", () => {
  it("names the module", () => {
    const refused = new ApiError(409, "module_failed", null, "teams");
    expect(userRefusal(refused, "otherwise")).toBe(usersTexts.moduleFailed("teams"));
    expect(usersTexts.moduleFailed("teams")).toContain("teams");
  });
});
