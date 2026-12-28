import { Box, Button, Hint, Message } from "@skali/kit";
import { useState } from "react";
import { calendarTexts } from "../texts";
import type { SentNow } from "./MailStep";

interface Props {
  disabled: boolean;
  send: () => Promise<SentNow>;
  sent: () => void;
}

/** Mails the post to the sender's own address, to see it as it arrives. */
export function MailSendNow({ disabled, send, sent }: Props) {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  async function sendNow() {
    if (busy || disabled) return;
    setSaid(null);
    setFailed(null);
    setBusy(true);
    try {
      const { result, reason } = await send();
      if (result === "sent") setSaid(calendarTexts.sentToYou);
      else setFailed(calendarTexts.notSent(reason ?? ""));
    } catch {
      setFailed(calendarTexts.sendFailed);
    }
    setBusy(false);
    sent();
  }

  return (
    <Box>
      <Hint>{calendarTexts.toMeHint}</Hint>
      {/* aria-disabled, not disabled, so that it keeps the focus */}
      <Button variant="outline" aria-disabled={busy || disabled} onClick={() => void sendNow()}>
        {calendarTexts.toMe}
      </Button>
      {failed && <Message>{failed}</Message>}
      <p role="status" className={said ? "" : "sr-only"}>
        {said}
      </p>
    </Box>
  );
}
