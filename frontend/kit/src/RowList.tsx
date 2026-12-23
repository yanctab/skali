import type { ReactNode } from "react";

/** Rows of like things, one under the other with a line between. For light surfaces. */
export function RowList({ children }: { children: ReactNode }) {
  return <ul className="flex flex-col divide-y divide-border">{children}</ul>;
}

interface RowProps {
  /** What the rows are read by, such as a time. It has a column of its own. */
  lead: ReactNode;
  title: string;
  /** Badges and the like, under the title. */
  marks?: ReactNode;
  /** What else there is to know, set quietly. */
  children?: ReactNode;
  /** The thing is off, such as cancelled: lead and title are struck through. Say so in a mark too. */
  struck?: boolean;
}

/** One row of a `RowList`. */
export function Row({ lead, title, marks, children, struck = false }: RowProps) {
  const off = struck ? "line-through text-muted" : "";
  return (
    <li className="flex gap-4 py-4 first:pt-0 last:pb-0">
      <div className={`flex w-16 shrink-0 flex-col tabular-nums ${off}`}>{lead}</div>
      <div className="flex min-w-0 flex-1 flex-col gap-1.5">
        <p className={`font-semibold leading-snug break-words ${off}`}>{title}</p>
        {marks && <div className="flex flex-wrap items-center gap-2">{marks}</div>}
        {children && <div className="text-sm break-words text-muted">{children}</div>}
      </div>
    </li>
  );
}
