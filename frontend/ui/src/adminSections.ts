// The admin pages: the shell's menu comes from the sections, the router's admin
// pages from the sections and their sub-pages. It is the platform's own; tiles never add entries
// (ADR 0012).

import type { IconName } from "lucide-react/dynamic";
import type { ComponentType } from "react";
import { GeneralPage } from "./GeneralPage";
import { GroupsPage } from "./GroupsPage";
import { McpPage } from "./McpPage";
import { PanelPage } from "./PanelPage";
import { ThemePage } from "./ThemePage";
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
  { id: "general", label: "General", icon: "settings", path: "/admin/general", page: GeneralPage },
  { id: "users", label: "Users", icon: "user", path: "/admin/users", page: UsersPage },
  { id: "groups", label: "Groups", icon: "users", path: "/admin/groups", page: GroupsPage },
  { id: "theme", label: "Theme", icon: "palette", path: "/admin/theme", page: ThemePage },
  { id: "mcp", label: "MCP", icon: "plug", path: "/admin/mcp", page: McpPage },
];

/** Admin pages reached from a section's page, without a menu entry of their own. */
export const adminSubPages: Pick<AdminSection, "path" | "page">[] = [];

/** An entry of the admin's part of the menu: a link to a page, or an action. */
export type AdminMenuItem = { label: string; icon: IconName } & (
  { kind: "link"; target: string } | { kind: "action"; onSelect: () => void }
);

/** The entry that starts the panel's edit view, and stops it. */
export function editPanelItem(editing: boolean, onSelect: () => void): AdminMenuItem {
  return editing
    ? { kind: "action", label: "Stop editing", icon: "pencil-off", onSelect }
    : { kind: "action", label: "Edit panel", icon: "pencil", onSelect };
}

/**
 * The menu entries of the pages, in order. Only an admin has any. The panel, at "/", has
 * none: the logo leads there.
 */
export function adminMenu(viewer: Viewer, sections = adminSections): AdminMenuItem[] {
  if (viewer !== "admin") {
    return [];
  }
  return sections
    .filter(({ path }) => path !== "/")
    .map(({ label, icon, path }) => ({ kind: "link", label, icon, target: path }));
}

/** The page the bare admin address opens: the first entry of the menu. */
export function firstAdminPage(sections = adminSections): string {
  return sections.find(({ path }) => path !== "/")?.path ?? "/";
}

/** The pages to mount. All but the panel, at "/", are for admins only. */
export function adminRoutes(sections = adminSections, subPages = adminSubPages) {
  return [...sections, ...subPages].map(({ path, page }) => ({
    path,
    page,
    adminOnly: path !== "/",
  }));
}
