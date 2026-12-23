import type { ComponentProps } from "react";

// Under the pointer: a tint, the underline drops and darkens, the arrow slides
const link = [
  "group/arrow -mx-1.5 inline-flex w-fit items-center gap-1.5 rounded-md px-1.5 font-semibold",
  "underline decoration-current/40 underline-offset-4",
  "transition-[background-color,text-decoration-color,text-underline-offset] duration-(--motion-duration) ease-(--motion-ease)",
  "motion-safe:hover:underline-offset-6",
  "hover:decoration-current",
].join(" ");

const looks = {
  light: "text-primary-ink hover:bg-primary-tint",
  dark: "text-accent-on-dark hover:bg-accent-on-dark/10",
};

const arrow =
  "size-4 shrink-0 transition-[translate] duration-(--motion-duration) ease-(--motion-ease) motion-safe:group-hover/arrow:translate-x-1";

interface ArrowLinkProps extends ComponentProps<"a"> {
  /** The surface it is on: `dark` for the hero. */
  on?: keyof typeof looks;
}

/**
 * A link that stands on its own and leads on, such as to all of a list of which
 * a few are shown. Not for a link within a sentence.
 */
export function ArrowLink({ children, on = "light", className = "", ...props }: ArrowLinkProps) {
  return (
    <a {...props} className={`${link} ${looks[on]} ${className}`}>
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
