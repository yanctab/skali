import { Outlet, useLocation, useMatch, useNavigate } from "react-router";
import { editRequestState } from "./editRequest";
import { useEditView } from "./editView";
import { MenuBar } from "./MenuBar";
import { loginAddress } from "./returnAddress";
import { useSession } from "./session";
import { useSiteName } from "./siteName";
import { userMenu } from "./userMenu";

export function Shell() {
  const { user, visitor, logout } = useSession();
  const navigate = useNavigate();
  const { name } = useSiteName();
  const { editing, setEditing } = useEditView();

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

  function editPanel() {
    if (pathname === "/") {
      setEditing(!editing);
    } else {
      navigate("/", { state: editRequestState });
    }
  }

  // Not on the panel. Nor before the server has said who is logged in: what a
  // visitor is not given would else come and go
  const known = user !== null || visitor;
  const back = known && pathname !== "/" ? { label: "Panel", target: "/" } : undefined;

  const menu = user
    ? {
        label: user.display_name,
        groups: userMenu(user.is_admin ? "admin" : "member", {
          editing,
          editPanel,
          logOut: leave,
        }),
      }
    : undefined;
  const login = visitor && !onLogin ? toLogin : undefined;

  return (
    <>
      <MenuBar name={name} back={back} menu={menu} login={login} />
      <main>
        <Outlet />
      </main>
    </>
  );
}
