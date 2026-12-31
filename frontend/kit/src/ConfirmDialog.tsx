import { useLayoutEffect, useRef, type ReactNode } from "react";
import { Button } from "./Button";
import { kitTexts } from "./texts";

interface ConfirmDialogProps {
  /** The word on the button that goes ahead. */
  confirmLabel: string;
  /** Going ahead cannot be undone: the button is the danger one. */
  destructive?: boolean;
  /** Nothing is to be decided, only told: no Cancel, only the one button. */
  informOnly?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
  /** The question. */
  children: ReactNode;
}

/** A question that has to be answered before anything else. Escape cancels. */
export function ConfirmDialog({
  confirmLabel,
  destructive = false,
  informOnly = false,
  onConfirm,
  onCancel,
  children,
}: ConfirmDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);

  // Only showModal keeps the rest of the page out of reach. Closed while it is
  // still on the page: only then does the browser give the focus back
  useLayoutEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);

  return (
    <dialog
      ref={dialog}
      onCancel={onCancel}
      className="m-auto max-w-sm rounded-panel surface-light p-5.5 shadow-panel backdrop:bg-text/40"
    >
      <p className="mb-4 wrap-anywhere">{children}</p>
      <div className="flex justify-end gap-2">
        {/* The first button gets the focus, so that Enter does no harm */}
        {!informOnly && (
          <Button variant="quiet" onClick={onCancel}>
            {kitTexts.cancel}
          </Button>
        )}
        <Button variant={destructive ? "danger" : "primary"} onClick={onConfirm}>
          {confirmLabel}
        </Button>
      </div>
    </dialog>
  );
}
