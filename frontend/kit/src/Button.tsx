import type { ButtonHTMLAttributes } from "react";

export function Button({ type = "button", ...props }: ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button
      type={type}
      className="cursor-pointer rounded-md bg-primary px-4 py-2 font-semibold text-on-primary disabled:opacity-60"
      {...props}
    />
  );
}
