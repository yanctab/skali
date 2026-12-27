import { Button, Hint, Message } from "@skali/kit";
import { useState } from "react";

/** How a send-now went, as the route answers it. */
export interface SentNow {
  result: "sent" | "failed" | "no_games";
  /** Why it failed. */
  reason: string | null;
}

/**
 * Mails the post the weekly mail sends next to the acting admin, to see what it looks like. On a
 * Saturday or Sunday that is next weekend's.
 */
export function MailSendNow({ send }: { send: () => Promise<SentNow> }) {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  async function sendNow() {
    setSaid(null);
    setFailed(null);
    setBusy(true);
    try {
      const { result, reason } = await send();
      if (result === "sent") setSaid("Sent to your address.");
      else if (result === "no_games")
        setSaid("The weekend the mail is about has no home games, so nothing was sent.");
      else setFailed(`Not sent: ${reason}.`);
    } catch {
      setFailed("Could not send the mail. Try again.");
    }
    setBusy(false);
  }

  return (
    <div className="flex flex-col items-start gap-3">
      <Hint>
        See the mail before turning it on: the post the weekly mail sends next, to your own address
        only, with what is saved. The weekly mail is still sent.
      </Hint>
      <Button variant="secondary" disabled={busy} onClick={() => void sendNow()}>
        Send now to me
      </Button>
      {failed && <Message>{failed}</Message>}
      <p role="status" className={said ? "" : "sr-only"}>
        {said}
      </p>
    </div>
  );
}
