import type { ComponentProps } from "react";

// Under the pointer: a tint, and the arrow slides
const link = [
  "group/arrow -mx-1.5 inline-flex min-h-11 w-fit items-center gap-1.5 self-start rounded-field px-1.5",
  "font-[650] no-underline",
  "transition-[background-color] duration-(--motion-duration) ease-(--motion-ease)",
].join(" ");

const looks = {
  light: "text-primary-ink hover:bg-primary-tint",
  dark: "text-accent-on-dark hover:bg-accent-on-dark/10",
};

const arrow =
  "size-[1.15em] shrink-0 transition-[translate] duration-(--motion-duration) ease-(--motion-ease) motion-safe:group-hover/arrow:translate-x-0.75";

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
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        className={arrow}
      >
        <path d="M5 12h14M13 6l6 6-6 6" />
      </svg>
    </a>
  );
}
