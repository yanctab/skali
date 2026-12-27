import { ApiError } from "@skali/client";
import { Button, ConfirmDialog, Hint, Message } from "@skali/kit";
import { useEffect, useRef, useState } from "react";
import type { SentNow } from "./MailSendNow";

/** What sending to everyone would do now, as the route answers it. */
export interface Coming {
  saturday: string;
  sunday: string;
  /** How many are on the list. */
  recipients: number;
  home_games: boolean;
  /** When the post of this weekend went out, if it has. */
  sent_at: string | null;
  under_way: boolean;
}

type Everyone = Omit<SentNow, "result"> & {
  result: "sent" | "partly_failed" | "failed" | "no_games" | "no_recipients";
};

const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long", timeZone: "UTC" });
/** In the reader's own time. */
const moment = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});

/** The two days, such as "16–17 August" or "31 May–1 June". */
function days({ saturday, sunday }: Coming): string {
  const [first, last] = [saturday, sunday].map((date) => new Date(`${date}T00:00:00Z`)) as [
    Date,
    Date,
  ];
  const from = first.getUTCMonth() === last.getUTCMonth() ? first.getUTCDate() : day.format(first);
  return `${from}–${day.format(last)}`;
}

/** What the dialog says, and its button; none when nothing is to be sent. */
export function question(coming: Coming): { text: string; confirm: string | null } {
  const { recipients, home_games, sent_at, under_way } = coming;
  const weekend = days(coming);
  const nothing = (text: string) => ({ text, confirm: null });
  if (under_way) return nothing(`The post for ${weekend} is being sent right now.`);
  if (!home_games)
    return nothing(`There are no home games on ${weekend}, so there is nothing to send.`);
  if (recipients === 0)
    return nothing(
      `There are no recipients for the post of ${weekend}, so there is nothing to send.`,
    );
  const whom = recipients === 1 ? "1 recipient" : `${recipients} recipients`;
  if (sent_at)
    return {
      text: `The post for ${weekend} was already sent on ${moment.format(new Date(sent_at))}. Send it again to ${whom}?`,
      confirm: "Send again",
    };
  return {
    text: `Send the post for ${weekend} to ${whom}? The weekly mail will not send it again.`,
    confirm: "Send to everyone",
  };
}

/** Why a press was refused, by the route's reason. */
const REFUSALS: Record<string, string> = {
  weekend_changed: "It is another weekend now, so nothing was sent. Press the button again.",
  sent_since:
    "The post was sent since you were asked, so nothing was sent. Press the button again to see when.",
  sending_under_way: "The post is being sent right now, so nothing more was sent.",
};

interface Props {
  read: () => Promise<Coming>;
  send: (saw: Pick<Coming, "saturday" | "sent_at">) => Promise<Everyone>;
  /** After a send, whatever came of it: the last sendings have changed. */
  sent: () => void;
}

/**
 * Mails the post the weekly mail sends next to the list, after saying what that does. It is the
 * danger button, as a mail to everyone cannot be taken back, and has a panel of its own, so that it
 * is not taken for Send now to me also where the theme's secondary colour is red.
 */
export function MailSendToAll({ read, send, sent }: Props) {
  const [asked, setAsked] = useState<Coming | null>(null);
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const wasAsked = useRef(false);

  // The focus goes back to the button when the dialog has closed, also while
  // it sends: else it is lost with the dialog and Tab starts over at the top
  useEffect(() => {
    if (asked) wasAsked.current = true;
    else if (wasAsked.current) {
      wasAsked.current = false;
      button.current?.focus();
    }
  }, [asked]);

  async function ask() {
    if (busy) return;
    setSaid(null);
    setFailed(null);
    setBusy(true);
    try {
      setAsked(await read());
    } catch {
      setFailed("Could not read the weekend. Try again.");
      setBusy(false);
    }
  }

  function close() {
    setAsked(null);
    setBusy(false);
  }

  async function confirm({ saturday, sent_at }: Coming) {
    // Busy until the answer, so that there is no second press meanwhile
    setAsked(null);
    try {
      const { result, reason } = await send({ saturday, sent_at });
      if (result === "sent") setSaid("Sent to everyone.");
      else if (result === "partly_failed") setFailed(`Some got nothing: ${reason}.`);
      else if (result === "failed") setFailed(`Not sent: ${reason}.`);
      else setSaid("There was nothing to send.");
    } catch (error) {
      const why = error instanceof ApiError ? REFUSALS[error.reason ?? ""] : undefined;
      setFailed(why ?? "Could not send. Check the last sendings before trying again.");
    }
    setBusy(false);
    sent();
  }

  const shown = asked && question(asked);
  return (
    <div className="flex flex-col items-start gap-3">
      <Hint>
        The post the weekly mail sends next, to everyone on the list, without waiting for the day to
        send. It counts as the weekend&apos;s sending.
      </Hint>
      {/* aria-disabled, not disabled, so that it can keep and take back the focus */}
      <Button ref={button} variant="danger" aria-disabled={busy} onClick={() => void ask()}>
        Send now to everyone
      </Button>
      {asked && shown && (
        <ConfirmDialog
          confirmLabel={shown.confirm ?? "OK"}
          destructive={shown.confirm !== null}
          informOnly={shown.confirm === null}
          onConfirm={shown.confirm ? () => void confirm(asked) : close}
          onCancel={close}
        >
          {shown.text}
        </ConfirmDialog>
      )}
      {failed && <Message>{failed}</Message>}
      <p role="status" className={said ? "" : "sr-only"}>
        {said}
      </p>
    </div>
  );
}
