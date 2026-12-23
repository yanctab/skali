// The name the panel goes by: the panel config's, or else the theme's. The menu bar
// and the browser tab show it on every page, also those that load no panel.

import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { client } from "./client";
import { theme } from "./theme";

interface SiteName {
  /** Null until the server has answered, so that no other name shows first. */
  name: string | null;
}

const SiteNameContext = createContext<SiteName | null>(null);

export function SiteNameProvider({ children }: { children: ReactNode }) {
  const [name, setName] = useState<string | null>(null);

  // When the server cannot be asked, the theme's name is shown
  useEffect(() => {
    client.panel().then(
      (panel) => setName(panel.name ?? theme.name),
      () => setName(theme.name),
    );
  }, []);

  useEffect(() => {
    if (name !== null) {
      document.title = name;
    }
  }, [name]);

  return <SiteNameContext value={{ name }}>{children}</SiteNameContext>;
}

export function useSiteName(): SiteName {
  return useContext(SiteNameContext)!;
}
