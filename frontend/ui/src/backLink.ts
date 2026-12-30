// The menu bar's link back to the panel: which pages show it, and to whom.

import type { User } from "@skali/client";
import { matchPath } from "react-router";
import { panelTexts } from "./texts/panel";

interface Session {
  user: User | null;
  visitor: boolean;
}

export function backLink({ user, visitor }: Session, pathname: string) {
  // Not on the panel. Nor before the server has said who is logged in: what a
  // visitor is not given would else come and go. And not for a visitor who is
  // logging in
  const known = user !== null || visitor;
  const loggingIn = visitor && matchPath("/login", pathname) !== null;
  if (!known || pathname === "/" || loggingIn) return undefined;
  // The name is what a screen reader hears, one phrase with its own word order
  return { label: panelTexts.panel, name: panelTexts.backToPanel, target: "/" };
}
