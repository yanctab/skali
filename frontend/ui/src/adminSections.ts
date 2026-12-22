// The one list of admin sections: the shell's menu and the router's admin
// pages both come from it. It is the platform's own; tiles never add entries
// (ADR 0012).

export type Viewer = "anonymous" | "member" | "admin";

export interface AdminSection {
  id: string;
}

/** The menu entries, in order. Only an admin has any. */
export function adminMenu(viewer: Viewer): AdminSection[] {
  return viewer === "admin" ? [] : [];
}
