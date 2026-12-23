// The one menu bar: the logo and name, the link back, the entries and the
// actions. It knows nothing about the session; what it shows is given to it.

import { buttonClass } from "@skali/kit";
import { ArrowLeft, Menu, X } from "lucide-react";
import type { IconName } from "lucide-react/dynamic";
import { useEffect, useId, useRef, useState } from "react";
import { Link, NavLink, useLocation } from "react-router";
import { Icon } from "./Icon";
import { useLogo } from "./theme";

export interface MenuEntry {
  label: string;
  target: string;
  /** A Lucide icon. */
  icon?: IconName;
}

export type MenuAction =
  /** A highlighted one is a button that stays in the bar on a narrow screen. */
  | { label: string; target: string; highlighted?: boolean }
  | { label: string; onSelect: () => void };

interface MenuBarProps {
  /** The name beside the logo; null while it is not known. */
  name: string | null;
  entries: MenuEntry[];
  /** A link back, shown beside the name. */
  back?: MenuEntry;
  actions: MenuAction[];
}

const item =
  "flex cursor-pointer items-center gap-2 rounded-full px-3 py-2 whitespace-nowrap text-on-hero/85 no-underline transition-[background-color,color] duration-(--motion-duration) ease-(--motion-ease) hover:bg-on-hero/10 hover:text-on-hero";

const entryItem = `${item} current-page:font-bold current-page:text-on-hero current-page-icon:text-accent`;

/**
 * The bar at the top of every page. Below Tailwind's `lg` the entries and the
 * plain actions are behind a button and open as one list under the bar.
 */
export function MenuBar({ name, entries, back, actions }: MenuBarProps) {
  const logo = useLogo();
  const listId = useId();
  const toggle = useRef<HTMLButtonElement>(null);
  // The address the list was opened at, so that going elsewhere closes it
  const { key } = useLocation();
  const [openedAt, setOpenedAt] = useState<string | null>(null);
  const open = openedAt === key;

  const highlighted = actions.filter((action) => "target" in action && action.highlighted);
  const plain = actions.filter((action) => !highlighted.includes(action));
  const folds = entries.length > 0 || plain.length > 0;

  useEffect(() => {
    if (!open) {
      return;
    }
    function close(event: KeyboardEvent) {
      if (event.key === "Escape") {
        // The list is on top: what is under it does not close as well
        event.stopPropagation();
        setOpenedAt(null);
        toggle.current?.focus();
      }
    }
    document.addEventListener("keydown", close, true);
    return () => document.removeEventListener("keydown", close, true);
  }, [open]);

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
        {folds && (
          <>
            <button
              ref={toggle}
              type="button"
              aria-expanded={open}
              aria-controls={listId}
              aria-label={open ? "Close menu" : "Open menu"}
              onClick={() => setOpenedAt(open ? null : key)}
              className={`ml-auto lg:hidden ${item}`}
            >
              {/* Not by name: the button is not to be blank while an icon loads */}
              {open ? <X size={24} /> : <Menu size={24} />}
            </button>
            <div
              id={listId}
              className={`${open ? "flex" : "hidden"} surface-dark absolute inset-x-0 top-full max-h-below-bar flex-col gap-1 overflow-y-auto border-b border-on-hero/20 px-4 py-2 sm:px-6 lg:static lg:ml-4 lg:flex lg:flex-1 lg:flex-row lg:items-center lg:overflow-visible lg:border-0 lg:p-0`}
            >
              {entries.length > 0 && (
                <nav aria-label="Main menu" className="flex flex-col gap-1 lg:flex-row">
                  {entries.map(({ label, target, icon }) => (
                    <NavLink key={target} to={target} className={entryItem}>
                      {icon && <Icon name={icon} size={18} />}
                      {label}
                    </NavLink>
                  ))}
                </nav>
              )}
              <div className="flex flex-col gap-1 lg:ml-auto lg:flex-row">
                {plain.map((action) =>
                  "target" in action ? (
                    <NavLink key={action.label} to={action.target} className={entryItem}>
                      {action.label}
                    </NavLink>
                  ) : (
                    <button
                      key={action.label}
                      type="button"
                      onClick={action.onSelect}
                      className={item}
                    >
                      {action.label}
                    </button>
                  ),
                )}
              </div>
            </div>
          </>
        )}
        {highlighted.map(
          (action) =>
            "target" in action && (
              <Link
                key={action.label}
                to={action.target}
                className={`${folds ? "" : "ml-auto"} ${buttonClass("accent")} no-underline`}
              >
                {action.label}
              </Link>
            ),
        )}
      </div>
    </header>
  );
}
