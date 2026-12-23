import type { ReactNode } from "react";

interface PageLayoutProps {
  title: string;
  /** Controls for the whole page, at the end of the title's row, on the dark band. */
  actions?: ReactNode;
  children: ReactNode;
}

/**
 * A page: its title on a dark band under the menu bar, over its content, both
 * centred on a wide screen. It gives a page its outer spacing: the frontend
 * around it adds none, so that the band reaches the edges of the window.
 */
export function PageLayout({ title, actions, children }: PageLayoutProps) {
  return (
    <>
      <div className="surface-dark hero-glow px-4 py-7 sm:px-6 lg:py-13">
        <div className="mx-auto flex max-w-6xl items-center justify-between gap-4">
          <h1 className="min-w-0 text-[2rem] leading-tight tracking-tight break-words lg:text-5xl">
            {title}
          </h1>
          {actions}
        </div>
      </div>
      <div className="px-4 py-6 sm:px-6">
        <div className="mx-auto max-w-6xl">{children}</div>
      </div>
    </>
  );
}
