import { describe, expect, it } from "vitest";
import { adminMenu, adminRoutes, adminSections, type AdminSection } from "./adminSections";
import { TileAccessPage } from "./TileAccessPage";

describe("admin sections", () => {
  it.each(["anonymous", "member"] as const)("offers no menu entries to: %s", (viewer) => {
    expect(adminMenu(viewer)).toEqual([]);
  });

  it("offers an admin Users, Groups, Theme and MCP, in that order", () => {
    expect(adminMenu("admin").map(({ label }) => label)).toEqual([
      "Users",
      "Groups",
      "Theme",
      "MCP",
    ]);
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

  it("routes a sub-page for admins only, without a menu entry", () => {
    const path = "/admin/groups/tile-access";
    expect({
      route: adminRoutes().find((route) => route.path === path),
      inMenu: adminMenu("admin").some((entry) => entry.kind === "link" && entry.target === path),
    }).toEqual({ route: { path, page: TileAccessPage, adminOnly: true }, inMenu: false });
  });
});
