// Who is logged in. The server's session cookie decides; this is what the
// pages show.

import type { User } from "@skali/client";
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { client } from "./client";

interface Session {
  /** Null for a visitor, and until the server has answered. */
  user: User | null;
  login(email: string, password: string): Promise<void>;
}

const SessionContext = createContext<Session | null>(null);

export function SessionProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<User | null>(null);

  useEffect(() => {
    // When the server cannot be asked, the visitor stays a visitor
    client.me().then(setUser, () => {});
  }, []);

  async function login(email: string, password: string) {
    setUser(await client.login(email, password));
  }

  return <SessionContext value={{ user, login }}>{children}</SessionContext>;
}

export function useSession(): Session {
  return useContext(SessionContext)!;
}
