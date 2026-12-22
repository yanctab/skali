import { Button, Menu } from "@skali/kit";
import { Link, NavLink, Outlet, useLocation, useMatch, useNavigate } from "react-router";
import { adminMenu } from "./adminSections";
import { Icon } from "./Icon";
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

  const sections = adminMenu(user?.is_admin ? "admin" : user ? "member" : "anonymous");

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
      {sections.length > 0 && (
        <Menu label="Admin">
          {sections.map(({ id, label, icon, path }) => (
            <NavLink key={id} to={path}>
              <Icon name={icon} size={18} />
              {label}
            </NavLink>
          ))}
        </Menu>
      )}
      <main className="p-4">
        <Outlet />
      </main>
    </>
  );
}
