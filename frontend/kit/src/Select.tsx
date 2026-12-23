import type { ComponentProps } from "react";
import { fieldClass } from "./control";

/** A choice of one, in the look of `TextInput`. Its options are `<option>`s. */
export function Select(props: ComponentProps<"select">) {
  return <select className={fieldClass} {...props} />;
}
