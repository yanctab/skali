import type { ReactNode } from "react";

interface MenuProps {
  /** What the menu is for, read out by screen readers. */
  label: string;
  /** Links. The one with `aria-current="page"` is marked. */
  children: ReactNode;
}

/** A row of links to choose between pages; it wraps on a narrow screen. */
export function Menu({ label, children }: MenuProps) {
  return (
    <nav
      aria-label={label}
      className="flex flex-wrap gap-1 border-b border-text/15 bg-surface px-2 [&>a]:flex [&>a]:items-center [&>a]:gap-2 [&>a]:border-b-2 [&>a]:border-transparent [&>a]:px-3 [&>a]:py-2 [&>a]:text-text [&>a]:no-underline [&>a[aria-current=page]]:border-primary [&>a[aria-current=page]]:font-semibold [&>a[aria-current=page]]:text-primary"
    >
      {children}
    </nav>
  );
}
