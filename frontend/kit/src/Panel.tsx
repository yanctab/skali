import type { ReactNode } from "react";

// The link's hover, not the panel's own: a lifted panel would slip from under
// the pointer at its edge. Pressed, it is not lifted, and so settles back
const lift = [
  "text-left transition-[translate,box-shadow] duration-(--motion-duration) ease-(--motion-ease)",
  "motion-safe:[@media(hover:hover)]:in-[a:hover:not(:active),button:hover:not(:active)]:-translate-y-(--motion-lift)",
  "[@media(hover:hover)]:in-[a:hover,button:hover]:shadow-xl",
].join(" ");

interface PanelProps {
  children: ReactNode;
  /** To be set when the panel is put in a link or a button: it then answers to the pointer. */
  clickable?: boolean;
}

/**
 * A card on a light page, for what belongs together: a form, a list, one thing
 * of several. It stacks what is in it. To make it lead somewhere, set `clickable` and put it in a link or
 * a button.
 */
export function Panel({ children, clickable = false }: PanelProps) {
  // A span, so that it may be put in a button
  const Box = clickable ? "span" : "div";
  // An atomic inline box: a link around it does not underline what is in it
  return (
    <Box
      className={`surface-light inline-flex h-full w-full flex-col gap-3 rounded-3xl p-6 align-top shadow-lg ring-1 shadow-text/5 ring-border ${
        clickable ? lift : ""
      }`}
    >
      {children}
    </Box>
  );
}
