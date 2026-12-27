import { useId, useLayoutEffect, useRef, type ReactNode } from "react";
import { Button } from "./Button";
import { kitTexts } from "./texts";

interface DialogProps {
  /** Names the dialog; it stays in view while the rest scrolls. */
  title: string;
  /** Escape or the close button closed it: stop rendering it. */
  onClose: () => void;
  children: ReactNode;
}

/**
 * A box over the page, for reading one thing closer. The rest of the page is out
 * of reach while it is open. It fills the width of a phone and scrolls where it
 * is higher than the window. Closed, it gives the focus back to what had it.
 */
export function Dialog({ title, onClose, children }: DialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const heading = useId();

  // Closed while it is still on the page: only then does the browser give the
  // focus back, should the caller drop it without `onClose`
  useLayoutEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);

  return (
    <dialog
      ref={dialog}
      aria-labelledby={heading}
      // Told late, so it can be of an opening that another has taken over from
      onClose={(event) => {
        if (!event.currentTarget.open) onClose();
      }}
      className="surface-light m-auto max-h-[calc(100dvh-2rem)] w-full max-w-full scroll-pt-24 overflow-y-auto overscroll-contain rounded-panel px-5.5 pb-5.5 wrap-anywhere shadow-panel backdrop:bg-text/40 sm:max-w-lg"
    >
      <div className="flex flex-col gap-4">
        <div className="sticky top-0 flex items-start gap-3 bg-surface pt-5.5">
          <h2
            id={heading}
            className="min-w-0 flex-1 font-display text-section-title font-extrabold"
          >
            {title}
          </h2>
          <Button variant="quiet" size="sm" onClick={() => dialog.current!.close()}>
            {kitTexts.close}
          </Button>
        </div>
        {children}
      </div>
    </dialog>
  );
}
