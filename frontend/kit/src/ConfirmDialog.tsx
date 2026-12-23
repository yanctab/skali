import { useEffect, useRef, type ReactNode } from "react";
import { Button } from "./Button";

interface ConfirmDialogProps {
  /** The word on the button that goes ahead. */
  confirmLabel: string;
  /** Going ahead cannot be undone: the button is the danger one. */
  destructive?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
  /** The question. */
  children: ReactNode;
}

/** A question that has to be answered before anything else. Escape cancels. */
export function ConfirmDialog({
  confirmLabel,
  destructive = false,
  onConfirm,
  onCancel,
  children,
}: ConfirmDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);

  // Only showModal keeps the rest of the page out of reach
  useEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);

  return (
    <dialog
      ref={dialog}
      onCancel={onCancel}
      className="m-auto max-w-sm rounded-2xl surface-light border border-border p-6 shadow-xl backdrop:bg-text/40"
    >
      <p className="mb-4">{children}</p>
      <div className="flex justify-end gap-2">
        {/* The first button gets the focus, so that Enter does no harm */}
        <Button variant="quiet" onClick={onCancel}>
          Cancel
        </Button>
        <Button variant={destructive ? "danger" : "primary"} onClick={onConfirm}>
          {confirmLabel}
        </Button>
      </div>
    </dialog>
  );
}
