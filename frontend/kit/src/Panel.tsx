import type { ReactNode } from "react";

// The link's hover, not the panel's own: a lifted panel would slip from under
// the pointer at its edge. Pressed, it is not lifted, and so settles back
const lift = [
  "text-left transition-[translate,background-color] duration-(--motion-duration) ease-(--motion-ease)",
  "motion-safe:not-in-[a:active,button:active]:link-hover:-translate-y-(--motion-lift)",
  "link-hover:bg-[color-mix(in_srgb,var(--theme-primary)_8%,var(--theme-surface))]",
].join(" ");

interface PanelProps {
  children: ReactNode;
  /** To be set when the panel is put in a link or a button: it then answers to the pointer. */
  clickable?: boolean;
}

/** The link or button around a `clickable` panel, with its corners for the focus ring. */
export const panelTargetClass = "block h-full w-full cursor-pointer rounded-panel no-underline";

/**
 * A card on a light page, for what belongs together: a form, a list, one thing
 * of several. It stacks what is in it. To make it lead somewhere, set `clickable` and put it in a link or
 * a button.
 */
export function Panel({ children, clickable = false }: PanelProps) {
  // A span, so that it may be put in a button
  const Box = clickable ? "span" : "div";
  // An atomic inline box: a link around it does not underline what is in it.
  // What people write breaks anywhere, so that one long word cannot widen the page
  return (
    <Box
      className={`kit-panel surface-light inline-flex h-full w-full flex-col gap-4 rounded-panel p-5.5 align-top shadow-panel wrap-anywhere ${
        clickable ? lift : ""
      }`}
    >
      {children}
    </Box>
  );
}
