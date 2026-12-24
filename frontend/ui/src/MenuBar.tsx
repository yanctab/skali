// The one menu bar: the logo and name, the link back, and at the far end the
// user's menu or the way to log in. It knows nothing about the session; what it
// shows is given to it.

import { buttonClass, Menu, type MenuGroup } from "@skali/kit";
import { ArrowLeft } from "lucide-react";
import { Link, NavLink, useLocation } from "react-router";
import { useLogo } from "./theme";

interface MenuBarProps {
  /** The name beside the logo; null while it is not known. */
  name: string | null;
  /** A link back, shown beside the name. */
  back?: { label: string; target: string };
  /** The logged-in user's menu. */
  menu?: { label: string; groups: MenuGroup[] };
  /** Where a visitor logs in. */
  login?: string;
}

/** The bar at the top of every page. */
export function MenuBar({ name, back, menu, login }: MenuBarProps) {
  const logo = useLogo();
  const { key } = useLocation();

  return (
    <header className="surface-dark sticky top-0 z-20 h-16 border-b border-on-hero/20 px-4 sm:px-6">
      <div className="mx-auto flex h-full max-w-6xl items-center gap-2">
        {/* A long name is cut off rather than push the bar wider or taller */}
        <Link
          to="/"
          className="-mx-3 flex min-w-0 items-center gap-3 rounded-full px-3 py-1 text-on-hero no-underline transition-[background-color] duration-(--motion-duration) ease-(--motion-ease) hover:bg-on-hero/10"
        >
          <img src={logo} alt="" className="size-8 object-contain" />
          <span title={name ?? undefined} className="truncate font-display text-lg font-extrabold">
            {name}
          </span>
        </Link>
        {back && (
          <Link
            to={back.target}
            className={`ml-2 shrink-0 text-on-hero no-underline ${buttonClass("ghost", "sm")} max-xs:p-2.5`}
          >
            <ArrowLeft size={16} aria-hidden />
            <span className="sr-only">Back to </span>
            {/* On a narrow phone the arrow has to do */}
            <span className="max-xs:sr-only">{back.label}</span>
          </Link>
        )}
        <div className="ml-auto flex shrink-0">
          {menu && <Menu {...menu} address={key} link={NavLink} />}
          {login && (
            <Link to={login} className={`${buttonClass("accent")} no-underline`}>
              Log in
            </Link>
          )}
        </div>
      </div>
    </header>
  );
}
