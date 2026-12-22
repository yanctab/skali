import type { InputHTMLAttributes } from "react";

export function TextInput(props: InputHTMLAttributes<HTMLInputElement>) {
  return (
    <input className="rounded-md border border-text/30 bg-surface px-3 py-2 text-text" {...props} />
  );
}
