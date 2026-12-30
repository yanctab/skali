// The one menu bar: the logo and name, the link back, and at the far end the
// user's menu or the way to log in. It knows nothing about the session; what it
// shows is given to it.

import { brandClass, buttonClass, Menu, TopBar, type MenuGroup } from "@skali/kit";
import { ArrowLeft } from "lucide-react";
import { Link, NavLink, useLocation } from "react-router";
import { panelTexts } from "./texts/panel";
import { useLogo } from "./theme";

interface MenuBarProps {
  /** The name beside the logo; null while it is not known. */
  name: string | null;
  /** A link back, shown beside the name; `name` is what it is called when read out. */
  back?: { label: string; name: string; target: string };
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
    <TopBar>
      {/* A long name is cut off rather than push the bar wider or taller */}
      <Link to="/" className={brandClass}>
        <img src={logo} alt="" className="size-8 object-contain" />
        <span title={name ?? undefined} className="truncate">
          {name}
        </span>
      </Link>
      {back && (
        <Link
          to={back.target}
          aria-label={back.name}
          className={`shrink-0 text-on-hero no-underline ${buttonClass("ghost", "sm")} max-xs:p-2.5`}
        >
          <ArrowLeft size={16} aria-hidden />
          {/* On a narrow phone the arrow has to do */}
          <span className="max-xs:hidden">{back.label}</span>
        </Link>
      )}
      <div className="ml-auto flex shrink-0">
        {menu && <Menu {...menu} address={key} link={NavLink} />}
        {login && (
          <Link to={login} className={`${buttonClass("accent")} no-underline`}>
            {panelTexts.logIn}
          </Link>
        )}
      </div>
    </TopBar>
  );
}
