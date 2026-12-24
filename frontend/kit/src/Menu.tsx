import {
  useEffect,
  useId,
  useRef,
  useState,
  type ComponentType,
  type MouseEventHandler,
  type ReactNode,
} from "react";
import { onOutsidePress } from "./outsidePress";

/** An entry of a menu: a link to an address, or an action. */
export type MenuItem = {
  label: string;
  /** A small picture before the words. It says nothing of its own. */
  icon?: ReactNode;
} & ({ to: string } | { onSelect: () => void });

export interface MenuGroup {
  /** What the group is, when that needs saying. */
  heading?: string;
  items: MenuItem[];
}

interface MenuProps {
  /** Whose menu it is: the words on its button, and the initials beside them. */
  label: string;
  /** Where the reader is. The menu closes when it changes. */
  address: string;
  /** What draws a link, such as a router's. It marks the page that is shown. */
  link: ComponentType<{
    to: string;
    className: string;
    onClick: MouseEventHandler;
    children: ReactNode;
  }>;
  groups: MenuGroup[];
}

/** The first letters of the first and the last word of a name. */
function initials(name: string): string {
  const words = name.trim().split(/\s+/);
  const ends = words.length > 1 ? [words[0], words[words.length - 1]] : words;
  return ends
    .map((word) => [...word][0] ?? "")
    .join("")
    .toUpperCase();
}

const entry =
  "flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2 text-left text-text no-underline transition-[background-color,color] duration-(--motion-duration) ease-(--motion-ease) hover:bg-primary-tint hover:text-primary-ink aria-[current=page]:bg-primary-tint aria-[current=page]:font-semibold aria-[current=page]:text-primary-ink";

/**
 * A button on the dark menu bar that opens a list of places to go and things to
 * do. On a narrow screen the button is only the initials. Escape closes it, as
 * does a press elsewhere on the page.
 */
export function Menu({ label, address, link: Link, groups }: MenuProps) {
  const listId = useId();
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  // The address the list was opened at, so that going elsewhere closes it
  const [openedAt, setOpenedAt] = useState<string | null>(null);
  const open = openedAt === address;
  const close = () => setOpenedAt(null);

  useEffect(() => {
    if (!open) {
      return;
    }
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") {
        // The list is on top: what is under it does not close as well
        event.stopPropagation();
        setOpenedAt(null);
        button.current?.focus();
      }
    }
    document.addEventListener("keydown", onKey, true);
    // The focus stays where the press puts it
    const unwatch = onOutsidePress(root.current!, () => setOpenedAt(null));
    return () => {
      document.removeEventListener("keydown", onKey, true);
      unwatch();
    };
  }, [open]);

  return (
    <div ref={root} className="relative shrink-0">
      <button
        ref={button}
        type="button"
        aria-expanded={open}
        aria-controls={listId}
        onClick={() => setOpenedAt(open ? null : address)}
        className="flex cursor-pointer items-center gap-2 rounded-full border border-on-hero/20 p-1 text-on-hero transition-[background-color] duration-(--motion-duration) ease-(--motion-ease) hover:bg-on-hero/10 aria-expanded:bg-on-hero/10 sm:pr-3"
      >
        <span
          aria-hidden
          className="grid size-8 place-items-center rounded-full bg-secondary font-display text-sm font-extrabold text-on-secondary"
        >
          {initials(label)}
        </span>
        <span className="max-w-48 truncate max-sm:sr-only">{label}</span>
        <svg
          aria-hidden
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
          className={`size-4 shrink-0 transition-[rotate] duration-(--motion-duration) ease-(--motion-ease) max-sm:hidden ${open ? "rotate-180" : ""}`}
        >
          <path d="m4 6 4 4 4-4" />
        </svg>
      </button>
      <div
        id={listId}
        hidden={!open}
        className="surface-light absolute top-full right-0 mt-3 max-h-[calc(100dvh-5rem)] w-60 overflow-y-auto rounded-2xl border border-border p-2 shadow-xl"
      >
        {groups.map(({ heading, items }, at) => (
          <div
            key={heading ?? at}
            role="group"
            aria-labelledby={heading && `${listId}-${at}`}
            className="border-border not-first:mt-2 not-first:border-t not-first:pt-2"
          >
            {heading && (
              <p id={`${listId}-${at}`} className="px-3 py-1 text-sm font-semibold text-muted">
                {heading}
              </p>
            )}
            <ul>
              {items.map((item) => (
                <li key={item.label}>
                  {"to" in item ? (
                    // The link to the page that is shown changes no address
                    <Link to={item.to} className={entry} onClick={close}>
                      {item.icon && <span aria-hidden>{item.icon}</span>}
                      {item.label}
                    </Link>
                  ) : (
                    <button
                      type="button"
                      onClick={() => {
                        close();
                        item.onSelect();
                      }}
                      className={entry}
                    >
                      {item.icon && <span aria-hidden>{item.icon}</span>}
                      {item.label}
                    </button>
                  )}
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
    </div>
  );
}
