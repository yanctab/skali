import type { ReactNode } from "react";
import { useTabs, type TabsProps } from "./Tabs";

interface PageLayoutProps {
  title: string;
  /**
   * Controls for the whole page, on the dark band: at the end of the title's
   * row, and after the lead on a narrow screen.
   */
  actions?: ReactNode;
  /** A line under the title on what the page is for. */
  lead?: ReactNode;
  /** At the foot of the band, such as a few counts read side by side. */
  foot?: ReactNode;
  /**
   * The page's main views: their tabs stand at the foot of the band, and the
   * view picked stands below, after `children`. `label`, `selected` and
   * `onSelect` as for `Tabs`.
   */
  tabs?: Omit<TabsProps, "on">;
  children?: ReactNode;
}

/**
 * A page: its title on a dark band under the menu bar, over its content, both
 * centred on a wide screen. A panel that comes first in the content overlaps the
 * band; anything else stays below it, and the band is as high either way. It gives a page its outer spacing: the frontend around it adds none, so
 * that the band reaches the edges of the window.
 */
export function PageLayout({ tabs, ...page }: PageLayoutProps) {
  return tabs ? <TabbedPage {...page} tabs={tabs} /> : layout(page);
}

function TabbedPage({ tabs, children, ...page }: Required<Pick<PageLayoutProps, "tabs">> & Page) {
  const { row, views } = useTabs({ ...tabs, on: "dark" });
  const body = (
    <>
      {children}
      {views}
    </>
  );
  return layout({ ...page, children: body }, row);
}

type Page = Omit<PageLayoutProps, "tabs">;

// A function and not a component, so that a page without tabs is one element
function layout({ title, actions, lead, foot, children }: Page, row?: ReactNode) {
  // A tab row stands on the band's foot, just above what overlaps it
  // The room is there whatever the content begins with, so that the band does not
  // change height from one view to the next, or while the content is loading
  const space = row ? "pt-8 pb-21" : "pt-8 pb-23";
  return (
    <div className="group/page">
      <div className={`surface-dark hero-glow px-4 sm:px-6 ${space}`}>
        <div className="mx-auto max-w-6xl">
          {/* The actions come after the lead, as a narrow screen shows them; where
              there is room they are set at the end of the title's row */}
          <div className="grid grid-cols-[minmax(0,1fr)] gap-x-5 sm:grid-cols-[minmax(0,1fr)_auto]">
            <h1 className="self-end text-page-title break-words">{title}</h1>
            {lead && (
              <p className="mt-2.5 max-w-160 text-tile-title/[1.55] opacity-86 sm:col-span-2">
                {lead}
              </p>
            )}
            {actions && (
              <div className="mt-4 flex flex-wrap items-end gap-x-5 gap-y-3 sm:col-start-2 sm:row-start-1 sm:mt-0 sm:self-end">
                {actions}
              </div>
            )}
          </div>
          {foot && <div className="mt-6">{foot}</div>}
          {row && <div className="mt-6 -mb-3">{row}</div>}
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
