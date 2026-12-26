import type { ReactNode } from "react";

/** Rows of like things, one under the other with a line between. For light surfaces. */
export function RowList({ children }: { children: ReactNode }) {
  return <ul className="flex flex-col divide-y divide-border">{children}</ul>;
}

interface RowProps {
  /**
   * What the rows are read by, such as a time. It has a column of its own, set
   * in the display face; a second line in it is a `LeadNote`.
   */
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
  const ink = struck ? off : "text-primary-ink";
  return (
    <li className="flex gap-3.5 py-3.5 first:pt-0 last:pb-0">
      <div
        className={`flex w-19 shrink-0 flex-col font-display text-row-lead font-extrabold tabular-nums [&_.text-sm]:font-body [&_.text-sm]:font-normal ${ink}`}
      >
        {lead}
      </div>
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1.5">
          <p className={`font-[650] wrap-anywhere ${off}`}>{title}</p>
          {marks && <div className="flex flex-wrap items-center gap-2">{marks}</div>}
        </div>
        {children && <div className="text-detail wrap-anywhere text-muted">{children}</div>}
      </div>
    </li>
  );
}

/** A second, smaller line in a row's `lead`, such as when something ends. */
export function LeadNote({ children }: { children: ReactNode }) {
  return <span className="font-body text-sm font-normal text-muted">{children}</span>;
}
