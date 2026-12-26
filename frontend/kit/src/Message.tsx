import type { ReactNode } from "react";

/** A message about something that went wrong, read out by screen readers. */
export function Message({ children }: { children: ReactNode }) {
  return (
    // A box of its own, so that it reads the same on the dark surface
    <p
      role="alert"
      className="flex gap-2.5 rounded-box border border-danger bg-[color-mix(in_srgb,var(--theme-danger)_6%,var(--theme-surface))] px-4 py-3 text-text"
    >
      <svg
        aria-hidden="true"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        className="mt-0.75 size-[1.15em] shrink-0 text-danger"
      >
        <circle cx="12" cy="12" r="9" />
        <path d="M12 7.5V13M12 16.5h.01" />
      </svg>
      <span className="min-w-0 break-words">{children}</span>
    </p>
  );
}
