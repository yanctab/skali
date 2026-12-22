import { useEffect, useRef, type ReactNode } from "react";
import { Button } from "./Button";

interface ConfirmDialogProps {
  /** The word on the button that goes ahead. */
  confirmLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
  /** The question. */
  children: ReactNode;
}

/** A question that has to be answered before anything else. Escape cancels. */
export function ConfirmDialog({ confirmLabel, onConfirm, onCancel, children }: ConfirmDialogProps) {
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
      className="m-auto max-w-sm rounded-lg border border-text/15 bg-surface p-4 text-text backdrop:bg-text/40"
    >
      <p className="mb-4">{children}</p>
      <div className="flex justify-end gap-2">
        {/* The first button gets the focus, so that Enter does no harm */}
        <Button variant="outline" onClick={onCancel}>
          Cancel
        </Button>
        <Button onClick={onConfirm}>{confirmLabel}</Button>
      </div>
    </dialog>
  );
}
