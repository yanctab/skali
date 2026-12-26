import { useId, type ReactNode, type Ref } from "react";

interface PopoverProps {
  ref?: Ref<HTMLDivElement>;
  /** Names the box; it stays in view while the rest scrolls. */
  title: string;
  /** What has to stay in view under the title, such as a refusal. */
  notices?: ReactNode;
  children: ReactNode;
}

/**
 * A box that opens over the page, under what it belongs to, which must be
 * `relative`. It is as wide as that, so that it never leaves the window
 * sideways, as high as its content, and never higher than the window less the
 * 5rem that `scroll-padding-top` keeps clear for the menu bar. It is a dialog that takes the focus; opening and closing it is the
 * caller's.
 */
export function Popover({ ref, title, notices, children }: PopoverProps) {
  const heading = useId();
  return (
    <div
      ref={ref}
      role="dialog"
      aria-labelledby={heading}
      tabIndex={-1}
      className="surface-light absolute inset-x-0 top-full z-10 mt-2 flex max-h-[calc(100dvh-5rem)] scroll-pt-24 flex-col gap-4 overflow-y-auto overscroll-contain rounded-panel px-5.5 pb-5.5 shadow-panel focus-visible:outline-accent"
    >
      <div className="sticky top-0 flex flex-col gap-2 bg-surface pt-5.5">
        {/* A whole number of pixels high, so that the box's height is one too */}
        <h2 id={heading} className="font-display text-section-title/6 font-extrabold break-words">
          {title}
        </h2>
        {notices}
      </div>
      {children}
    </div>
  );
}
