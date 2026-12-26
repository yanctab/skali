import { Menu } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter, NavLink } from "react-router";
import { describe, expect, it } from "vitest";
import { userMenu } from "./userMenu";

const actions = { editing: false, editPanel: () => {}, logOut: () => {} };

/** The dropdown of a viewer as it is written into the page. */
function dropdown(viewer: "member" | "admin", editing = false) {
  const menu = h(Menu, {
    label: "Ann Berg",
    address: "a",
    link: NavLink,
    groups: userMenu(viewer, { ...actions, editing }),
  });
  return renderToStaticMarkup(h(MemoryRouter, null, menu));
}

/** The words of its headings, links and buttons, after the menu's own button. */
const words = (markup: string) =>
  [...markup.replace(/^.*?<\/button>/, "").matchAll(/>([^<>]+)</g)].map(([, word]) => word);

describe("the menu at the top right", () => {
  it("is one closed button with the user's name and initials", () => {
    const [button] = /<button.*?<\/button>/.exec(dropdown("member"))!;
    expect(button).toContain('aria-expanded="false"');
    expect(button).toMatch(/>AB<.*>Ann Berg</);
  });

  it("gives a member Account and Log out, and nothing else", () => {
    expect(words(dropdown("member"))).toEqual(["Account", "Log out"]);
  });

  it("gives an admin the Admin group over Account and Log out", () => {
    expect(words(dropdown("admin"))).toEqual([
      "Admin",
      "Edit panel",
      "General",
      "Users",
      "Groups",
      "Theme",
      "MCP",
      "Account",
      "Log out",
    ]);
  });

  it("offers to stop editing while edit view is on", () => {
    expect(words(dropdown("admin", true))[1]).toBe("Stop editing");
  });

  it("does what Edit panel is for when it is chosen", () => {
    let chosen = false;
    const [admin] = userMenu("admin", { ...actions, editPanel: () => (chosen = true) });
    const [first] = admin.items;
    if ("onSelect" in first) {
      first.onSelect();
    }
    expect(chosen).toBe(true);
  });

  it("has nothing in it for a visitor", () => {
    expect(userMenu("anonymous", actions)).toEqual([]);
  });
});
