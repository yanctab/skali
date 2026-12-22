import type { ReactNode } from "react";

interface PageLayoutProps {
  title: string;
  /** Controls for the whole page, at the end of the heading's row. */
  actions?: ReactNode;
  children: ReactNode;
}

/** A page: its heading over its content, centred on a wide screen. */
export function PageLayout({ title, actions, children }: PageLayoutProps) {
  return (
    <div className="mx-auto max-w-6xl">
      <div className="mb-4 flex items-center justify-between gap-4">
        <h1 className="text-xl font-semibold">{title}</h1>
        {actions}
      </div>
      {children}
    </div>
  );
}
