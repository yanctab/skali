import type { ComponentProps } from "react";
import { fieldClass } from "./control";
import { useField } from "./FormField";

export function TextInput(props: ComponentProps<"input">) {
  const field = useField();
  return <input className={fieldClass} {...field} {...props} />;
}
