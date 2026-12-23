import type { ReactNode } from "react";

/** A message about something that went wrong, read out by screen readers. */
export function Message({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="rounded-xl border border-danger bg-surface px-4 py-3 text-danger">
      {children}
    </p>
  );
}
