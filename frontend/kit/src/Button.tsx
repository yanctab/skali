import type { ButtonHTMLAttributes } from "react";

const variants = {
  primary: "bg-primary text-on-primary",
  /** For a coloured background: takes its text colour. */
  outline: "border border-current",
  /** The one thing that stands out on a dark surface. */
  accent: "bg-accent text-on-accent",
};

type Variant = keyof typeof variants;

/** The look of a button, for a link that is to look like one. */
export function buttonClass(variant: Variant): string {
  return `cursor-pointer rounded-full px-4 py-2 font-semibold disabled:opacity-60 ${variants[variant]}`;
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant };

export function Button({ type = "button", variant = "primary", ...props }: ButtonProps) {
  return <button type={type} className={buttonClass(variant)} {...props} />;
}
