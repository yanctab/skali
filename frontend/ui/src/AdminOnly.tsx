import { useEffect, type ReactNode } from "react";
import { Navigate, useLocation } from "react-router";
import { NotPermittedPage } from "./NotPermittedPage";
import { loginAddress } from "./returnAddress";
import { useSession } from "./session";

/**
 * A page for admins. A visitor goes to login and back, anyone else sees the
 * not permitted page. Display only: the server refuses them on every admin
 * route.
 */
export function AdminOnly({ children }: { children: ReactNode }) {
  const { user, visitor, refresh } = useSession();
  const { pathname, search, hash } = useLocation();

  // Asked again when the page is opened: the session may have ended since, and
  // a page need not request anything that would tell
  useEffect(() => {
    void refresh();
  }, []);

  if (visitor) {
    return <Navigate to={loginAddress(pathname + search + hash)} replace />;
  }
  // Nothing before the server has said who is logged in
  if (user === null) {
    return null;
  }
  return user.is_admin ? children : <NotPermittedPage />;
}
