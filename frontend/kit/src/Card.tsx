import type { ReactNode } from "react";

interface CardProps {
  /** Left out, or empty, the card starts with its title. */
  icon?: ReactNode;
  title: string;
  status: string;
  /** Shown faded: there is nothing to open. */
  disabled?: boolean;
  /** Turned off: shown grey with a dashed border. It can still be selected. */
  switchedOff?: boolean;
  selected?: boolean;
}

/** One card of a grid. To make it lead somewhere, put it in a link. */
export function Card({
  icon,
  title,
  status,
  disabled = false,
  switchedOff = false,
  selected = false,
}: CardProps) {
  // The content fades, not the border: the selection of a switched-off card stays clear
  const faded = switchedOff ? "opacity-50 grayscale" : disabled ? "opacity-60" : "";
  const border = selected
    ? "border-primary ring-2 ring-primary ring-offset-2 ring-offset-background"
    : `border-text/15 ${disabled && !switchedOff ? "" : "hover:border-primary"}`;
  // Spans only, so that a card may be put in a button
  return (
    <span
      className={`flex h-full items-center gap-3 rounded-lg border p-4 ${border} ${
        switchedOff ? "border-dashed bg-text/5" : "bg-surface"
      }`}
    >
      {icon && <span className={`shrink-0 text-primary ${faded}`}>{icon}</span>}
      <span className={`flex min-w-0 flex-col ${faded}`}>
        <span className="font-semibold break-words">{title}</span>
        <span className="text-sm text-text/70">{status}</span>
      </span>
    </span>
  );
}
