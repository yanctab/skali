import type { ComponentProps } from "react";

/** A choice of one, in the look of `TextInput`. Its options are `<option>`s. */
export function Select(props: ComponentProps<"select">) {
  return (
    <select
      className="rounded-md border border-text/30 bg-surface px-3 py-2 text-text"
      {...props}
    />
  );
}
