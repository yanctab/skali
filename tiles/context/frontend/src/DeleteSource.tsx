import { ApiError } from "@skali/client";
import { Button, ConfirmDialog, Message } from "@skali/kit";
import { useEffect, useRef, useState } from "react";
import { contextTexts } from "./texts";

interface DeleteSourceProps {
  /** The number of pages in the library now; null when no source is set up any more. */
  countPages: () => Promise<number | null>;
  remove: () => Promise<void>;
  /** The source is no longer there. */
  onGone: () => void;
}

/** Why the source was not deleted, by the server's reason. */
export function refusal(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.status === 403) return contextTexts.deleteForbidden;
    if (error.reason === "crawl_running") return contextTexts.deleteWhileCrawling;
  }
  // The answer was lost, so the source may well be gone
  return contextTexts.deleteUnanswered;
}

/** What is asked before the source goes, with the number of pages that go with it. */
export const question = (pages: number) => contextTexts.deleteQuestion(pages);

/** The button that deletes the source, and the question it asks first. */
export function DeleteSource({ countPages, remove, onGone }: DeleteSourceProps) {
  // The number of pages the open question names; null while none is open
  const [pages, setPages] = useState<number | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const button = useRef<HTMLDivElement>(null);
  // The question takes the focus and does not give it back
  const refocus = useRef(false);

  useEffect(() => {
    if (pages !== null || !refocus.current) return;
    refocus.current = false;
    button.current?.querySelector("button")?.focus();
  }, [pages]);

  async function ask() {
    if (waiting) return;
    setMessage(null);
    setWaiting(true);
    try {
      // Counted now: a crawl may have run since the page was loaded
      const count = await countPages();
      if (count === null) return onGone();
      refocus.current = true;
      setPages(count);
    } catch {
      setMessage(contextTexts.countFailed);
    }
    setWaiting(false);
  }

  async function confirm() {
    setPages(null);
    setWaiting(true);
    try {
      await remove();
      return onGone();
    } catch (error) {
      if (error instanceof ApiError && error.reason === "no_source") return onGone();
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  return (
    <div className="flex flex-col gap-2 border-t border-border pt-4">
      {message && <Message>{message}</Message>}
      <div ref={button}>
        {/* Not `disabled` while it waits, which would drop the focus */}
        <Button variant="quiet" aria-disabled={waiting} onClick={ask}>
          {contextTexts.deleteSource}
        </Button>
      </div>
      {pages !== null && (
        <ConfirmDialog
          destructive
          confirmLabel={contextTexts.deleteSource}
          onConfirm={confirm}
          onCancel={() => setPages(null)}
        >
          {question(pages)}
        </ConfirmDialog>
      )}
    </div>
  );
}
