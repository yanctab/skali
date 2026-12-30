// What is in the menu at the top right, by who is logged in.

import type { MenuGroup, MenuItem } from "@skali/kit";
import type { IconName } from "lucide-react/dynamic";
import { adminMenu, editPanelItem, type AdminMenuItem, type Viewer } from "./adminSections";
import { Icon } from "./Icon";
import { panelTexts } from "./texts/panel";

const icon = (name: IconName) => <Icon name={name} size={18} />;

function adminItem(entry: AdminMenuItem): MenuItem {
  const shown = { label: entry.label, icon: icon(entry.icon) };
  return entry.kind === "link"
    ? { ...shown, to: entry.target }
    : { ...shown, onSelect: entry.onSelect };
}

interface Actions {
  /** True while the panel's edit view is on. */
  editing: boolean;
  /** Starts the edit view, or stops it. */
  editPanel: () => void;
  logOut: () => void;
}

export function userMenu(viewer: Viewer, { editing, editPanel, logOut }: Actions): MenuGroup[] {
  // A visitor has no menu: the bar gives them the way to log in
  if (viewer === "anonymous") {
    return [];
  }
  const entries = adminMenu(viewer);
  // Edit view is the admin's too, and comes first
  const admin = (
    viewer === "admin" ? [editPanelItem(editing, editPanel), ...entries] : entries
  ).map(adminItem);
  return [
    ...(admin.length > 0 ? [{ heading: panelTexts.adminHeading, items: admin }] : []),
    {
      items: [
        { label: panelTexts.account, icon: icon("circle-user"), to: "/account" },
        { label: panelTexts.logOut, icon: icon("log-out"), onSelect: logOut },
      ],
    },
  ];
}
