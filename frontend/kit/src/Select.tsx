import type { ComponentProps } from "react";
import { fieldClass } from "./control";
import { useField } from "./FormField";

/** A choice of one, in the look of `TextInput`. Its options are `<option>`s. */
export function Select(props: ComponentProps<"select">) {
  const field = useField();
  return <select className={fieldClass} {...field} {...props} />;
}
