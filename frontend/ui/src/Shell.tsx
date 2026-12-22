import { Outlet, useLocation, useMatch, useNavigate } from "react-router";
import { adminMenu } from "./adminSections";
import { MenuBar, type MenuAction } from "./MenuBar";
import { loginAddress } from "./returnAddress";
import { useSession } from "./session";
import { useSiteName } from "./siteName";

export function Shell() {
  const { user, visitor, logout } = useSession();
  const navigate = useNavigate();
  const { name } = useSiteName();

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

  const entries = sections.map(({ label, icon, path }) => ({ label, icon, target: path }));
  // Not on the panel, nor beside an entry that leads there. Nor before the
  // server has said who is logged in: an admin would see it come and go
  const known = user !== null || visitor;
  const hasPanel = pathname === "/" || entries.some(({ target }) => target === "/");
  const back = known && !hasPanel ? { label: "Panel", target: "/" } : undefined;

  const actions: MenuAction[] = [];
  if (user) {
    actions.push({ label: "Account", target: "/account" }, { label: "Log out", onSelect: leave });
  }
  if (visitor && !onLogin) {
    actions.push({ label: "Log in", target: toLogin, highlighted: true });
  }

  return (
    <>
      <MenuBar name={name} entries={entries} back={back} actions={actions} />
      <main>
        <Outlet />
      </main>
    </>
  );
}
