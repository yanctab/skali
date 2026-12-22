import { Outlet } from "react-router";
import { theme } from "./theme";

export function Shell() {
  return (
    <>
      <header className="flex items-center gap-3 bg-primary px-4 py-3 text-on-primary">
        <img src={theme.logo} alt="" className="size-8" />
        <span className="text-lg font-semibold">{theme.name}</span>
      </header>
      <main className="p-4">
        <Outlet />
      </main>
    </>
  );
}
