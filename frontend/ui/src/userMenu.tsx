// What is in the menu at the top right, by who is logged in.

import type { MenuGroup } from "@skali/kit";
import type { Viewer } from "./adminSections";
import { Icon } from "./Icon";

export function userMenu(viewer: Viewer, logOut: () => void): MenuGroup[] {
  return [
    {
      items: [
        { label: "Account", icon: <Icon name="circle-user" size={18} />, to: "/account" },
        { label: "Log out", icon: <Icon name="log-out" size={18} />, onSelect: logOut },
      ],
    },
  ];
}
