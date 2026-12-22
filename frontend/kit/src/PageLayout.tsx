import type { ReactNode } from "react";

/** A page: its heading over its content, centred on a wide screen. */
export function PageLayout({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="mx-auto max-w-5xl">
      <h1 className="mb-4 text-xl font-semibold">{title}</h1>
      {children}
    </div>
  );
}
