import type { ButtonHTMLAttributes, ReactNode, Ref } from "react";

// What moves a button: the lift under the pointer, and settling back when
// pressed. A button that is disabled, or `aria-disabled` while it waits, stays
// put; a link is never either
const lift =
  "motion-safe:not-disabled:not-aria-disabled:hover:-translate-y-(--motion-lift) motion-safe:not-disabled:not-aria-disabled:active:translate-y-0";

// The trailing icon slides while its button is hovered
const slide =
  "shrink-0 transition-[translate] duration-(--motion-duration) ease-(--motion-ease) motion-safe:group-not-disabled:group-not-aria-disabled:group-hover:translate-x-1";

const variants = {
  /** The one thing that stands out: at most one per view. */
  accent: `border-transparent bg-accent text-on-accent not-disabled:not-aria-disabled:hover:bg-accent-hover ${lift}`,
  /** The main action of a form or a page. */
  primary: `border-transparent bg-primary text-on-primary not-disabled:not-aria-disabled:hover:bg-primary-hover ${lift}`,
  /** A second action beside the main one that still has to be seen. */
  secondary: `border-transparent bg-secondary text-on-secondary not-disabled:not-aria-disabled:hover:bg-secondary-hover ${lift}`,
  /** A second action on a light surface that is not to stand out: only its edge. */
  outline: `border-primary-ink/50 text-primary-ink not-disabled:not-aria-disabled:hover:bg-primary-tint ${lift}`,
  /** For dark surfaces and the band: takes their text colour. */
  ghost: "border-current/45 not-disabled:not-aria-disabled:hover:bg-current/12",
  /** The least of them, on light surfaces: cancel, remove and the like. */
  quiet: "border-transparent text-primary-ink not-disabled:not-aria-disabled:hover:bg-primary-tint",
  /** For what cannot be undone. */
  danger: `border-transparent bg-danger text-surface not-disabled:not-aria-disabled:hover:bg-[color-mix(in_srgb,var(--theme-danger)_85%,var(--theme-text))] ${lift}`,
};

// A finger high, also without a second line. `sm` is for where room is short
const sizes = {
  sm: "px-3 py-1 text-sm",
  md: "min-h-11 px-5 py-2 text-base",
  lg: "min-h-11 px-6 py-3 text-lg",
};

export type ButtonVariant = keyof typeof variants;
export type ButtonSize = keyof typeof sizes;

/** The look of a button, for a link that is to look like one. */
export function buttonClass(variant: ButtonVariant, size: ButtonSize = "md"): string {
  return `group inline-flex cursor-pointer items-center justify-center gap-2 rounded-full border font-[650] transition-[translate,background-color] duration-(--motion-duration) ease-(--motion-ease) disabled:cursor-default disabled:opacity-60 aria-disabled:cursor-default aria-disabled:opacity-60 ${sizes[size]} ${variants[variant]}`;
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** A small picture after the words, such as an arrow. It says nothing of its own. */
  trailingIcon?: ReactNode;
  /** The button itself, such as to give it the focus back. */
  ref?: Ref<HTMLButtonElement>;
};

// A waiting button keeps the focus, so presses still reach it: they do nothing,
// and a submit button's form is not sent, also not by Enter in one of its fields
const ignore = (event: { preventDefault: () => void }) => event.preventDefault();

export function Button({
  type = "button",
  variant = "primary",
  size,
  trailingIcon,
  children,
  onClick,
  ...props
}: ButtonProps) {
  const waiting = props["aria-disabled"] === true || props["aria-disabled"] === "true";
  return (
    <button
      type={type}
      className={buttonClass(variant, size)}
      {...props}
      onClick={waiting ? ignore : onClick}
    >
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
