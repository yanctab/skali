import type { ReactNode } from "react";

/** A message about something that went wrong, read out by screen readers. */
export function Message({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="rounded-md border border-danger bg-surface px-3 py-2 text-danger">
      {children}
    </p>
  );
}
