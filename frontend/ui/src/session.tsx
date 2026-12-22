// Who is logged in. The server's session cookie decides; this is what the
// pages show.

import type { User } from "@skali/client";
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { client } from "./client";

interface Session {
  /** Null for a visitor, and until the server has answered. */
  user: User | null;
  /** True once the server has answered that nobody is logged in. */
  visitor: boolean;
  /** Asks the server again who is logged in. */
  refresh(): Promise<void>;
  login(email: string, password: string): Promise<void>;
  logout(): Promise<void>;
}

const SessionContext = createContext<Session | null>(null);

export function SessionProvider({ children }: { children: ReactNode }) {
  // Undefined until the server has answered
  const [answer, setUser] = useState<User | null>();
  const user = answer ?? null;
  const visitor = answer === null;

  // When the server cannot be asked, what is shown stays
  const ask = () => client.me().then(setUser, () => {});

  useEffect(() => {
    void ask();
  }, []);

  async function login(email: string, password: string) {
    setUser(await client.login(email, password));
  }

  // A logout can fail because the session had already ended, so the server
  // is asked who is logged in now
  async function logout() {
    await client.logout().catch(() => {});
    await ask();
  }

  return (
    <SessionContext value={{ user, visitor, refresh: ask, login, logout }}>
      {children}
    </SessionContext>
  );
}

export function useSession(): Session {
  return useContext(SessionContext)!;
}
