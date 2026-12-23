import type { ComponentProps } from "react";
import { fieldClass } from "./control";

export function TextInput(props: ComponentProps<"input">) {
  return <input className={fieldClass} {...props} />;
}
