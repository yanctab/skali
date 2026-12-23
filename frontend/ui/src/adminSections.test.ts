import { describe, expect, it } from "vitest";
import { adminMenu, adminRoutes, adminSections, type AdminSection } from "./adminSections";

describe("admin sections", () => {
  it.each(["anonymous", "member"] as const)("offers no menu entries to: %s", (viewer) => {
    expect(adminMenu(viewer)).toEqual([]);
  });

  it("offers an admin Panel, Users, Groups and Theme, in that order", () => {
    expect(adminMenu("admin").map(({ label }) => label)).toEqual([
      "Panel",
      "Users",
      "Groups",
      "Theme",
    ]);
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
    expect({ menu: adminMenu("admin", list), routes: adminRoutes(list) }).toEqual({
      menu: [...adminMenu("admin"), audit],
      routes: [...adminRoutes(), { path: "/admin/audit", page: audit.page, adminOnly: true }],
    });
  });
});
