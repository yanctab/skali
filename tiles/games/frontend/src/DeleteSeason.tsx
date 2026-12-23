import { ApiError } from "@skali/client";
import { Button, ConfirmDialog, Message } from "@skali/kit";
import { useEffect, useRef, useState } from "react";

interface DeleteSeasonProps {
  name: string;
  /** The number of games stored for the season now; null when it is gone. */
  countGames: () => Promise<number | null>;
  remove: () => Promise<void>;
  /** The season is no longer there; `said` says how. */
  onGone: (said: string) => void;
}

/** Why the season was not deleted, by the server's reason. */
function refusal(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.status === 403) return "You may no longer delete seasons.";
    if (error.reason === "sync_running") {
      return "A sync of this season is running, so nothing is deleted. Wait a minute, then try again.";
    }
  }
  // The answer was lost, so the season may well be gone
  return "No answer came back, and the season may or may not be deleted. Reload the page to see.";
}

/** The button that deletes a season, and the question it asks first. */
export function DeleteSeason({ name, countGames, remove, onGone }: DeleteSeasonProps) {
  // The number of games the open question names; null while none is open
  const [games, setGames] = useState<number | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const button = useRef<HTMLDivElement>(null);
  // The question takes the focus and does not give it back
  const refocus = useRef(false);

  useEffect(() => {
    if (games !== null || !refocus.current) return;
    refocus.current = false;
    button.current?.querySelector("button")?.focus();
  }, [games]);

  const gone = () => onGone(`${name} is no longer there.`);

  async function ask() {
    if (waiting) return;
    setMessage(null);
    setWaiting(true);
    try {
      // Counted now: a sync may have run since the page was loaded
      const count = await countGames();
      if (count === null) return gone();
      refocus.current = true;
      setGames(count);
    } catch {
      setMessage("Could not count the season's games. Try again.");
    }
    setWaiting(false);
  }

  async function confirm() {
    setGames(null);
    setWaiting(true);
    try {
      await remove();
      return onGone(`${name} is deleted.`);
    } catch (error) {
      if (error instanceof ApiError && error.reason === "season_unknown") return gone();
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  return (
    <div className="flex max-w-sm flex-col gap-2 border-t border-border pt-3">
      {message && <Message>{message}</Message>}
      <div ref={button}>
        {/* Not `disabled` while it waits, which would drop the focus */}
        <Button variant="quiet" aria-disabled={waiting} onClick={ask}>
          Delete season<span className="sr-only"> {name}</span>
        </Button>
      </div>
      {games !== null && (
        <ConfirmDialog
          destructive
          confirmLabel="Delete season"
          onConfirm={confirm}
          onCancel={() => setGames(null)}
        >
          {games === 0
            ? `Delete ${name}? It has no stored games.`
            : `Delete ${name} and its ${games} stored ${games === 1 ? "game" : "games"}?`}{" "}
          Its sync dates and run log go too. This cannot be undone.
        </ConfirmDialog>
      )}
    </div>
  );
}
