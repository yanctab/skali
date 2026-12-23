// The admin pages: the shell's menu comes from the sections, the router's admin
// pages from the sections and their sub-pages. It is the platform's own; tiles never add entries
// (ADR 0012).

import type { IconName } from "lucide-react/dynamic";
import type { ComponentType } from "react";
import { GroupsPage } from "./GroupsPage";
import { McpPage } from "./McpPage";
import { PanelPage } from "./PanelPage";
import { ThemePage } from "./ThemePage";
import { TileAccessPage } from "./TileAccessPage";
import { UsersPage } from "./UsersPage";

export type Viewer = "anonymous" | "member" | "admin";

export interface AdminSection {
  id: string;
  label: string;
  /** A Lucide icon. */
  icon: IconName;
  path: string;
  page: ComponentType;
}

export const adminSections: AdminSection[] = [
  { id: "panel", label: "Panel", icon: "layout-grid", path: "/", page: PanelPage },
  { id: "users", label: "Users", icon: "user", path: "/admin/users", page: UsersPage },
  { id: "groups", label: "Groups", icon: "users", path: "/admin/groups", page: GroupsPage },
  { id: "theme", label: "Theme", icon: "palette", path: "/admin/theme", page: ThemePage },
  { id: "mcp", label: "MCP", icon: "plug", path: "/admin/mcp", page: McpPage },
];

/** Admin pages reached from a section's page, without a menu entry of their own. */
export const adminSubPages: Pick<AdminSection, "path" | "page">[] = [
  { path: "/admin/groups/tile-access", page: TileAccessPage },
];

/** The menu entries, in order. Only an admin has any. */
export function adminMenu(viewer: Viewer, sections = adminSections): AdminSection[] {
  return viewer === "admin" ? sections : [];
}

/** The pages to mount. All but the panel, at "/", are for admins only. */
export function adminRoutes(sections = adminSections, subPages = adminSubPages) {
  return [...sections, ...subPages].map(({ path, page }) => ({
    path,
    page,
    adminOnly: path !== "/",
  }));
}
