import type { ReactNode } from "react";

interface PanelProps {
  children: ReactNode;
  /** To be set when the panel is put in a link or a button: it then answers to the pointer. */
  clickable?: boolean;
}

/**
 * A card on a light page, for what belongs together: a form, a list, one thing
 * of several. To make it lead somewhere, set `clickable` and put it in a link or
 * a button.
 */
export function Panel({ children, clickable = false }: PanelProps) {
  // A span, so that it may be put in a button
  const Box = clickable ? "span" : "div";
  // An atomic inline box: a link around it does not underline what is in it
  return (
    <Box
      className={`surface-light inline-block h-full w-full rounded-3xl p-6 align-top shadow-lg ring-1 shadow-text/5 ring-border ${
        clickable ? "text-left" : ""
      }`}
    >
      {children}
    </Box>
  );
}
