import type { ReactNode } from "react";

interface CardProps {
  icon: ReactNode;
  title: string;
  status: string;
  /** Shown faded: there is nothing to open. */
  disabled?: boolean;
}

/** One card of a grid. To make it lead somewhere, put it in a link. */
export function Card({ icon, title, status, disabled = false }: CardProps) {
  return (
    <div
      className={`flex h-full items-center gap-3 rounded-lg border border-text/15 bg-surface p-4 ${
        disabled ? "opacity-60" : "hover:border-primary"
      }`}
    >
      <span className="shrink-0 text-primary">{icon}</span>
      <span className="flex min-w-0 flex-col">
        <span className="font-semibold break-words">{title}</span>
        <span className="text-sm text-text/70">{status}</span>
      </span>
    </div>
  );
}
