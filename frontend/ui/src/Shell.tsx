import { Button } from "@skali/kit";
import { Link, Outlet, useLocation, useMatch, useNavigate } from "react-router";
import { loginAddress } from "./returnAddress";
import { useSession } from "./session";
import { theme } from "./theme";

export function Shell() {
  const { user, visitor, logout } = useSession();
  const navigate = useNavigate();

  const { pathname, search, hash } = useLocation();
  const onLogin = useMatch("/login") !== null;
  // The fragment there is a one-time secret, which must not be copied
  const onSetup = useMatch("/setup") !== null;
  const toLogin = onSetup ? "/login" : loginAddress(pathname + search + hash);

  async function leave() {
    // The page is left first: one that needs a login would else send to login
    navigate("/");
    await logout();
  }

  return (
    <>
      <header className="flex items-center gap-3 bg-primary px-4 py-3 text-on-primary">
        <img src={theme.logo} alt="" className="size-8" />
        <span className="text-lg font-semibold">{theme.name}</span>
        {user && (
          <div className="ml-auto flex items-center gap-4">
            {user.is_admin && (
              <Link to="/admin" className="text-on-primary">
                Admin
              </Link>
            )}
            <Link to="/account" className="text-on-primary">
              Account
            </Link>
            <Button variant="outline" onClick={leave}>
              Log out
            </Button>
          </div>
        )}
        {visitor && !onLogin && (
          <Link to={toLogin} className="ml-auto text-on-primary">
            Log in
          </Link>
        )}
      </header>
      <main className="p-4">
        <Outlet />
      </main>
    </>
  );
}
