import type { ReactNode } from "react";

interface PageLayoutProps {
  title: string;
  /** Controls for the whole page, at the end of the title's row, on the dark band. */
  actions?: ReactNode;
  /** A line under the title on what the page is for. */
  lead?: ReactNode;
  /** At the foot of the band, such as a few counts read side by side. */
  foot?: ReactNode;
  children: ReactNode;
}

/**
 * A page: its title on a dark band under the menu bar, over its content, both
 * centred on a wide screen. A panel that comes first in the content overlaps the
 * band. It gives a page its outer spacing: the frontend around it adds none, so
 * that the band reaches the edges of the window.
 */
export function PageLayout({ title, actions, lead, foot, children }: PageLayoutProps) {
  return (
    <div className="group/page">
      <div className="surface-dark hero-glow px-4 py-8 group-panel-first/page:pb-23 sm:px-6">
        <div className="mx-auto max-w-6xl">
          <div className="flex flex-wrap items-end justify-between gap-x-5 gap-y-3">
            <h1 className="min-w-0 text-page-title break-words">{title}</h1>
            {actions}
          </div>
          {lead && <p className="mt-2.5 max-w-160 text-tile-title/[1.55] opacity-86">{lead}</p>}
          {foot && <div className="mt-6">{foot}</div>}
        </div>
      </div>
      <div className="relative px-4 pt-6 pb-14 group-panel-first/page:-mt-15 sm:px-6">
        <div data-page-body className="mx-auto flex max-w-6xl flex-col gap-5">
          {children}
        </div>
      </div>
    </div>
  );
}
