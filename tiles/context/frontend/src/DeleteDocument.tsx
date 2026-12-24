import { ApiError } from "@skali/client";
import { Button, ConfirmDialog, Message } from "@skali/kit";
import { useEffect, useRef, useState } from "react";

interface DeleteDocumentProps {
  /** The title the document has in the library. */
  title: string;
  remove: () => Promise<void>;
  /** The document is no longer in the library. */
  onGone: () => void;
}

/** The button that deletes a document, and the question it asks first. */
export function DeleteDocument({ title, remove, onGone }: DeleteDocumentProps) {
  const [asking, setAsking] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const button = useRef<HTMLDivElement>(null);
  // The question takes the focus and does not give it back
  const refocus = useRef(false);

  useEffect(() => {
    if (asking || !refocus.current) return;
    refocus.current = false;
    button.current?.querySelector("button")?.focus();
  }, [asking]);

  function ask() {
    if (waiting) return;
    setMessage(null);
    refocus.current = true;
    setAsking(true);
  }

  async function confirm() {
    setAsking(false);
    setWaiting(true);
    try {
      await remove();
      return onGone();
    } catch (error) {
      if (error instanceof ApiError && error.reason === "no_document") return onGone();
      setMessage(
        error instanceof ApiError && error.status === 403
          ? "You may no longer delete documents."
          : // The answer was lost, so the document may well be gone
            "No answer came back, and the document may or may not be deleted. Reload the page to see.",
      );
    }
    setWaiting(false);
  }

  return (
    <div className="flex max-w-3xl flex-col gap-2 border-t border-border pt-4">
      {message && <Message>{message}</Message>}
      <div ref={button}>
        {/* Not `disabled` while it waits, which would drop the focus */}
        <Button variant="quiet" aria-disabled={waiting} onClick={ask}>
          Delete document
        </Button>
      </div>
      {asking && (
        <ConfirmDialog
          destructive
          confirmLabel="Delete document"
          onConfirm={confirm}
          onCancel={() => setAsking(false)}
        >
          Delete “{title}”? It leaves the library, so neither the search nor an LLM finds it any
          more. This cannot be undone.
        </ConfirmDialog>
      )}
    </div>
  );
}
