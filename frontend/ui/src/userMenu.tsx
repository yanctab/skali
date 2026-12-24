// What is in the menu at the top right, by who is logged in.

import type { MenuGroup, MenuItem } from "@skali/kit";
import type { IconName } from "lucide-react/dynamic";
import { adminMenu, type AdminMenuItem, type Viewer } from "./adminSections";
import { Icon } from "./Icon";

const icon = (name: IconName) => <Icon name={name} size={18} />;

function adminItem(entry: AdminMenuItem): MenuItem {
  const shown = { label: entry.label, icon: icon(entry.icon) };
  return entry.kind === "link"
    ? { ...shown, to: entry.target }
    : { ...shown, onSelect: entry.onSelect };
}

export function userMenu(viewer: Viewer, logOut: () => void): MenuGroup[] {
  // A visitor has no menu: the bar gives them the way to log in
  if (viewer === "anonymous") {
    return [];
  }
  const admin = adminMenu(viewer).map(adminItem);
  return [
    ...(admin.length > 0 ? [{ heading: "Admin", items: admin }] : []),
    {
      items: [
        { label: "Account", icon: icon("circle-user"), to: "/account" },
        { label: "Log out", icon: icon("log-out"), onSelect: logOut },
      ],
    },
  ];
}
