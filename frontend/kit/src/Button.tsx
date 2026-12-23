import type { ButtonHTMLAttributes, ReactNode } from "react";

// What moves a button: the lift under the pointer, and settling back when
// pressed. Both carry the same guards, so that the press wins over the hover.
// A disabled button stays put; a link is never disabled
const lift =
  "motion-safe:[@media(hover:hover)]:not-disabled:hover:-translate-y-(--motion-lift) motion-safe:[@media(hover:hover)]:not-disabled:active:translate-y-0";

// The trailing icon slides while its button is hovered
const slide =
  "shrink-0 transition-[translate] duration-(--motion-duration) ease-(--motion-ease) motion-safe:[@media(hover:hover)]:group-[&:not(:disabled):hover]:translate-x-1";

const variants = {
  /** The one thing that stands out: at most one per view. */
  accent: `border-transparent bg-accent text-on-accent shadow-md shadow-accent-glow [@media(hover:hover)]:not-disabled:hover:shadow-xl [@media(hover:hover)]:not-disabled:active:shadow-md ${lift}`,
  /** The main action of a form or a page. */
  primary: `border-transparent bg-primary text-on-primary [@media(hover:hover)]:not-disabled:hover:bg-primary-hover ${lift}`,
  /** A second action beside the main one that still has to be seen. */
  secondary: `border-transparent bg-secondary text-on-secondary [@media(hover:hover)]:not-disabled:hover:bg-secondary-hover ${lift}`,
  /** For dark surfaces and the band: takes their text colour. */
  ghost: "border-current [@media(hover:hover)]:not-disabled:hover:bg-current/12",
  /** The least of them, on light surfaces: cancel, remove and the like. */
  quiet: [
    "relative border-transparent text-primary-ink",
    "[@media(hover:hover)]:not-disabled:hover:bg-primary-tint",
    // The underline. Without motion it is there at once
    "after:absolute after:inset-x-4 after:bottom-1 after:h-0.5 after:origin-left after:bg-current after:opacity-0",
    "after:transition-[opacity,scale] after:duration-(--motion-duration) after:ease-(--motion-ease)",
    "[@media(hover:hover)]:not-disabled:hover:after:opacity-100",
    "motion-safe:after:scale-x-0 motion-safe:[@media(hover:hover)]:not-disabled:hover:after:scale-x-100",
  ].join(" "),
  /** For what cannot be undone. */
  danger: `border-transparent bg-danger text-surface [@media(hover:hover)]:not-disabled:hover:bg-[color-mix(in_srgb,var(--theme-danger)_85%,var(--theme-text))] ${lift}`,
};

const sizes = {
  sm: "px-3 py-1 text-sm",
  md: "px-4 py-2",
  lg: "px-6 py-3 text-lg",
};

export type ButtonVariant = keyof typeof variants;
export type ButtonSize = keyof typeof sizes;

/** The look of a button, for a link that is to look like one. */
export function buttonClass(variant: ButtonVariant, size: ButtonSize = "md"): string {
  return `group inline-flex cursor-pointer items-center justify-center gap-2 rounded-full border font-semibold transition-[translate,box-shadow,background-color] duration-(--motion-duration) ease-(--motion-ease) disabled:cursor-default disabled:opacity-60 ${sizes[size]} ${variants[variant]}`;
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** A small picture after the words, such as an arrow. It says nothing of its own. */
  trailingIcon?: ReactNode;
};

export function Button({
  type = "button",
  variant = "primary",
  size,
  trailingIcon,
  children,
  ...props
}: ButtonProps) {
  return (
    <button type={type} className={buttonClass(variant, size)} {...props}>
      {/* One flex item, so that the words stay one run of text */}
      <span>{children}</span>
      {trailingIcon && (
        <span aria-hidden className={slide}>
          {trailingIcon}
        </span>
      )}
    </button>
  );
}
