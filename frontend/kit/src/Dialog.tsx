import { useId, useLayoutEffect, useRef, type ReactNode } from "react";
import { Button } from "./Button";
import { kitTexts } from "./texts";

interface DialogProps {
  /** Names the dialog; it stays in view while the rest scrolls. */
  title: string;
  /** Escape or the close button closed it: stop rendering it. */
  onClose: () => void;
  /**
   * Asked first at Escape, the close button and a tap beside a sheet. True
   * keeps it open: something in it would be lost, so ask about it here.
   */
  holds?: () => boolean;
  children: ReactNode;
  /**
   * It rises from the foot of the window, as wide as that, and a tap on the page
   * over it closes it too: for reading, with nothing that could be lost.
   */
  sheet?: boolean;
}

/**
 * A box over the page, for reading one thing closer. The rest of the page is out
 * of reach while it is open. It fills the width of a phone and scrolls where it
 * is higher than the window. Closed, it gives the focus back to what had it.
 */
export function Dialog({ title, onClose, holds, children, sheet = false }: DialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const heading = useId();

  // Closed while it is still on the page: only then does the browser give the
  // focus back, should the caller drop it without `onClose`
  useLayoutEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);

  /** By its button or a tap beside it: closed unless it holds. */
  const close = () => {
    if (!holds?.()) dialog.current!.close();
  };

  return (
    <dialog
      ref={dialog}
      aria-labelledby={heading}
      // Told late, so it can be of an opening that another has taken over from
      onClose={(event) => {
        if (event.currentTarget.open) return;
        // A browser may close it at a second Escape, whatever `onCancel` said
        if (holds?.()) event.currentTarget.showModal();
        else onClose();
      }}
      // Escape
      onCancel={(event) => {
        if (holds?.()) event.preventDefault();
      }}
      // The dialog itself is the target only of a tap beside its content
      onClick={(event) => {
        if (sheet && event.target === event.currentTarget) close();
      }}
      className={`surface-light w-full max-w-full scroll-pt-24 overflow-y-auto overscroll-contain wrap-anywhere shadow-panel backdrop:bg-text/40 ${
        sheet
          ? "mt-auto mb-0 max-h-[85dvh] rounded-t-panel"
          : "m-auto max-h-[calc(100dvh-2rem)] rounded-panel sm:max-w-lg"
      }`}
    >
      {/* The room round the content is its own, so that a tap there is not one beside */}
      <div className="flex flex-col gap-4 px-5.5 pb-5.5">
        <div className="sticky top-0 flex items-start gap-3 bg-surface pt-5.5">
          <h2
            id={heading}
            className="min-w-0 flex-1 font-display text-section-title font-extrabold"
          >
            {title}
          </h2>
          <Button variant="quiet" size="sm" onClick={close}>
            {kitTexts.close}
          </Button>
        </div>
        {children}
      </div>
    </dialog>
  );
}
