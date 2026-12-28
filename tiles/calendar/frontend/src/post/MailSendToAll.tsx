import { ApiError } from "@skali/client";
import { Box, Button, ConfirmDialog, Hint, Message, dateFormat } from "@skali/kit";
import { useEffect, useRef, useState } from "react";
import { calendarTexts } from "../texts";
import { said } from "./checks";
import type { MailPreview, SentNow } from "./MailStep";

const day = dateFormat({ day: "numeric", month: "long", timeZone: "UTC" });

/** The two days, such as "16–17 August" or "31 May–1 June". */
function days({ saturday, sunday }: MailPreview): string {
  const [first, last] = [saturday, sunday].map((date) => new Date(`${date}T00:00:00Z`)) as [
    Date,
    Date,
  ];
  const from = first.getUTCMonth() === last.getUTCMonth() ? first.getUTCDate() : day.format(first);
  return `${from}–${day.format(last)}`;
}

/** One question of the dialog, and the word on its button. */
export interface Question {
  lines: string[];
  confirm: string;
}

/**
 * What is asked before the post goes to everyone, one question after the other:
 * a second one when the weekend was sent already.
 */
export function questions(preview: MailPreview, games: number): Question[] {
  const { checks, recipients, png_base64 } = preview;
  const warnings = checks
    .filter((check) => check.code === "test_inbox" || check.code === "sent_already")
    .map(said);
  if (!png_base64) warnings.push(calendarTexts.noPictureInMail);
  const first = {
    lines: [calendarTexts.askEveryone(days(preview), games, recipients.count), ...warnings],
    confirm: calendarTexts.confirmEveryone,
  };
  if (!checks.some((check) => check.code === "sent_already")) return [first];
  const again = {
    lines: [calendarTexts.askAgain(recipients.count)],
    confirm: calendarTexts.confirmAgain,
  };
  return [first, again];
}

/** Why a send was refused, by the route's reason. */
function refused(reason: string | undefined): string {
  if (reason === "weekend_changed") return calendarTexts.refusedWeekendChanged;
  if (reason === "sent_since") return calendarTexts.refusedSentSince;
  if (reason === "sending_under_way") return calendarTexts.refusedUnderWay;
  return calendarTexts.sendFailed;
}

interface Props {
  preview: MailPreview;
  /** How many games are ticked. */
  games: number;
  disabled: boolean;
  send: () => Promise<SentNow>;
  /** After a send, whatever came of it. */
  sent: () => void;
}

/**
 * Mails the post to the list, after saying what that does. It is the danger
 * button, as a mail to everyone cannot be taken back, in a tinted box of its
 * own, so that it is not taken for To me first.
 */
export function MailSendToAll({ preview, games, disabled, send, sent }: Props) {
  // The questions as they were when the button was pressed, and which is open
  const [asked, setAsked] = useState<{ all: Question[]; at: number; send: Props["send"] } | null>(
    null,
  );
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<string | null>(null);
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

  function ask() {
    if (busy || disabled) return;
    setDone(null);
    setFailed(null);
    setAsked({ all: questions(preview, games), at: 0, send });
  }

  async function confirm(open: NonNullable<typeof asked>) {
    if (open.at + 1 < open.all.length) {
      setAsked({ ...open, at: open.at + 1 });
      return;
    }
    // Busy until the answer, so that there is no second press meanwhile
    setAsked(null);
    setBusy(true);
    try {
      const { result, reason } = await open.send();
      if (result === "sent") setDone(calendarTexts.sentToEveryone);
      else if (result === "partly_failed") setFailed(calendarTexts.someGotNothing(reason ?? ""));
      else setFailed(calendarTexts.notSent(reason ?? ""));
    } catch (error) {
      setFailed(refused(error instanceof ApiError ? (error.reason ?? undefined) : undefined));
    }
    setBusy(false);
    sent();
  }

  const question = asked?.all[asked.at];
  return (
    <Box tinted>
      <Hint>{calendarTexts.toEveryoneHint}</Hint>
      {/* aria-disabled, not disabled, so that it can keep and take back the focus */}
      <Button ref={button} variant="danger" aria-disabled={busy || disabled} onClick={ask}>
        {calendarTexts.toEveryone(preview.recipients.count)}
      </Button>
      {asked && question && (
        <ConfirmDialog
          // A new dialog for each question, so that Cancel has the focus again
          key={asked.at}
          confirmLabel={question.confirm}
          destructive
          onConfirm={() => void confirm(asked)}
          onCancel={() => setAsked(null)}
        >
          {question.lines.map((line) => (
            <span key={line} className="block">
              {line}
            </span>
          ))}
        </ConfirmDialog>
      )}
      {failed && <Message>{failed}</Message>}
      <p role="status" className={done ? "" : "sr-only"}>
        {done}
      </p>
    </Box>
  );
}
