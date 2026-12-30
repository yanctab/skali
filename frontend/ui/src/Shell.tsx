import { PageFooter } from "@skali/kit";
import { Outlet, useLocation, useMatch, useNavigate } from "react-router";
import { backLink } from "./backLink";
import { editRequestState } from "./editRequest";
import { useEditView } from "./editView";
import { MenuBar } from "./MenuBar";
import { loginAddress } from "./returnAddress";
import { useSession } from "./session";
import { useSiteName } from "./siteName";
import { useLogo } from "./theme";
import { userMenu } from "./userMenu";

export function Shell() {
  const { user, visitor, logout } = useSession();
  const navigate = useNavigate();
  const { name } = useSiteName();
  const logo = useLogo();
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

  const back = backLink({ user, visitor }, pathname);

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
    // As high as the window at least, so that the footer is at its foot on a short page
    <div className="flex min-h-dvh flex-col">
      <MenuBar name={name} back={back} menu={menu} login={login} />
      <main className="grow">
        <Outlet />
      </main>
      <PageFooter logo={logo} name={name} />
    </div>
  );
}
