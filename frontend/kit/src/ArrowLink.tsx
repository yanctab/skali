import type { ComponentProps } from "react";

// Under the pointer: a tint, the underline drops and darkens, the arrow slides
const link = [
  "group/arrow -mx-1.5 inline-flex w-fit items-center gap-1.5 rounded-md px-1.5 font-semibold text-primary-ink",
  "underline decoration-current/40 underline-offset-4",
  "transition-[background-color,text-decoration-color,text-underline-offset] duration-(--motion-duration) ease-(--motion-ease)",
  "[@media(hover:hover)]:hover:bg-primary-tint [@media(hover:hover)]:hover:underline-offset-6",
  "[@media(hover:hover)]:hover:decoration-current",
].join(" ");

const arrow =
  "size-4 shrink-0 transition-[translate] duration-(--motion-duration) ease-(--motion-ease) motion-safe:[@media(hover:hover)]:group-[&:hover]/arrow:translate-x-1";

/**
 * A link that stands on its own and leads on, such as to all of a list of which
 * a few are shown. Not for a link within a sentence. For light surfaces.
 */
export function ArrowLink({ children, className = "", ...props }: ComponentProps<"a">) {
  return (
    <a {...props} className={`${link} ${className}`}>
      <span>{children}</span>
      <svg
        aria-hidden
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        className={arrow}
      >
        <path d="M2.5 8h11M9 3.5 13.5 8 9 12.5" />
      </svg>
    </a>
  );
}
