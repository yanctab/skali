import type { ComponentProps } from "react";

/**
 * A link that stands on its own and leads on, such as to all of a list of which
 * a few are shown. Not for a link within a sentence. For light surfaces.
 */
export function ArrowLink({ children, className = "", ...props }: ComponentProps<"a">) {
  return (
    <a
      {...props}
      className={`-mx-1.5 inline-flex items-center gap-1.5 rounded-md px-1.5 font-semibold text-primary-ink underline decoration-current/40 underline-offset-4 ${className}`}
    >
      <span>{children}</span>
      <svg
        aria-hidden
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        className="size-4 shrink-0"
      >
        <path d="M2.5 8h11M9 3.5 13.5 8 9 12.5" />
      </svg>
    </a>
  );
}
