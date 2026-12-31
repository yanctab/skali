import type { ComponentProps } from "react";
import { fieldClass } from "./control";
import { useField } from "./FormField";

// `aria-disabled` alone does not stop a file field: a press opens its dialog, and
// a file can be dropped on it
const ignore = (event: { preventDefault: () => void }) => event.preventDefault();
const refusing = { onClick: ignore, onDrop: ignore, onChange: undefined };

export function TextInput(props: ComponentProps<"input">) {
  const field = useField();
  const waiting =
    props.type === "file" && (props["aria-disabled"] === true || props["aria-disabled"] === "true");
  return <input className={fieldClass} {...field} {...props} {...(waiting && refusing)} />;
}
