import { Button } from "@skali/kit";
import { Link, Outlet, useNavigate } from "react-router";
import { useSession } from "./session";
import { theme } from "./theme";

export function Shell() {
  const { user, logout } = useSession();
  const navigate = useNavigate();

  async function leave() {
    await logout();
    navigate("/");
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
      </header>
      <main className="p-4">
        <Outlet />
      </main>
    </>
  );
}
