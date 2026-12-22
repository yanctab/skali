import type { ButtonHTMLAttributes } from "react";

const variants = {
  primary: "bg-primary text-on-primary",
  /** For a coloured background: takes its text colour. */
  outline: "border border-current",
};

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: keyof typeof variants };

export function Button({ type = "button", variant = "primary", ...props }: ButtonProps) {
  return (
    <button
      type={type}
      className={`cursor-pointer rounded-md px-4 py-2 font-semibold disabled:opacity-60 ${variants[variant]}`}
      {...props}
    />
  );
}
