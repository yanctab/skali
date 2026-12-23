import type { ComponentProps } from "react";
import { fieldClass } from "./control";
import { useField } from "./FormField";

/** A box for several lines. It grows no wider than its place, only taller. */
export function TextArea(props: ComponentProps<"textarea">) {
  const field = useField();
  return <textarea className={`resize-y ${fieldClass}`} rows={4} {...field} {...props} />;
}
