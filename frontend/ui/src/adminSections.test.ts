import { describe, expect, it } from "vitest";
import {
  adminMenu,
  adminRoutes,
  adminSections,
  firstAdminPage,
  type AdminSection,
} from "./adminSections";

describe("admin sections", () => {
  it.each(["anonymous", "member"] as const)("offers no menu entries to: %s", (viewer) => {
    expect(adminMenu(viewer)).toEqual([]);
  });

  it("offers an admin General, Users, Groups, Theme and MCP, in that order", () => {
    expect(adminMenu("admin").map(({ label }) => label)).toEqual([
      "General",
      "Users",
      "Groups",
      "Theme",
      "MCP",
    ]);
  });

  it("opens the first entry of the menu at the bare admin address", () => {
    expect(firstAdminPage()).toBe("/admin/general");
  });

  it("opens General at /admin/general to admins only", () => {
    expect(adminRoutes().find(({ path }) => path === "/admin/general")).toMatchObject({
      adminOnly: true,
    });
  });

  it("still routes the panel, which has no menu entry", () => {
    expect(adminRoutes().find(({ path }) => path === "/")).toMatchObject({ adminOnly: false });
  });

  it("gives one added entry one menu item and one route", () => {
    const audit: AdminSection = {
      id: "audit",
      label: "Audit log",
      icon: "scroll-text",
      path: "/admin/audit",
      page: () => null,
    };
    const list = [...adminSections, audit];
    expect({ menu: adminMenu("admin", list), routes: adminRoutes(list, []) }).toEqual({
      menu: [
        ...adminMenu("admin"),
        { kind: "link", label: "Audit log", icon: "scroll-text", target: "/admin/audit" },
      ],
      routes: [
        ...adminRoutes(adminSections, []),
        { path: "/admin/audit", page: audit.page, adminOnly: true },
      ],
    });
  });

  it("has no route for the Tile access page, which leaves its address to the not found page", () => {
    const paths = adminRoutes().map(({ path }) => path);
    expect(paths).not.toContain("/admin/groups/tile-access");
  });
});
