import { ApiError } from "@skali/client";
import { Button, Hint, Message, Panel, type TilePageProps } from "@skali/kit";
import { useEffect, useRef, useState } from "react";
import { RemoveQuestion, SuggestionVerdict } from "./AskForNewTime";
import { DraftList } from "./DraftList";
import { removeDraft, type Draft, type Verdict } from "./requests";
import { SendToCoaches } from "./SendToCoaches";
import { day, dayName, gameTitle, type CalendarEvent } from "./schedule";
import { calendarTexts } from "./texts";

/** A draft that stops the sending, as the server has it. */
export interface Blocked {
  id: number;
  game: CalendarEvent;
  why: "clash" | "game_gone" | "date_past" | "not_yours" | "request_open";
  /** Of each suggestion, where the draft clashes. */
  verdicts: Verdict[];
}

/** What `POST /games/requests/send` answers: what was sent, or what stops it. */
type Answer = { requests: number; to: string } | { blocked: Blocked[] };

const refusals: Record<string, () => string> = {
  no_responsible: () => calendarTexts.noResponsible,
  responsible_unavailable: () => calendarTexts.responsibleUnavailable,
  mail_failed: () => calendarTexts.mailFailed,
  nothing_to_send: () => calendarTexts.nothingToSend,
};

/** What to say when a request was not sent. */
export function sendRefusal(error: unknown): string {
  const reason = error instanceof ApiError ? (error.reason ?? "") : "";
  return refusals[reason]?.() ?? calendarTexts.requestFailed;
}

const why = {
  clash: () => calendarTexts.blockedClash,
  game_gone: () => calendarTexts.blockedGone,
  request_open: () => calendarTexts.blockedOpen,
  date_past: () => calendarTexts.blockedPast,
  not_yours: () => calendarTexts.blockedNotYours,
};

interface BlockedDraftsProps {
  blocked: Blocked[];
  onRemove: (draft: Blocked) => void;
}

/** Every draft that stops the sending, with why. */
export function BlockedDrafts({ blocked, onRemove }: BlockedDraftsProps) {
  return (
    <div className="flex flex-col gap-3">
      <Message>{calendarTexts.draftsBlocked}</Message>
      <ul className="flex flex-col divide-y divide-border">
        {blocked.map((draft) => (
          <li key={draft.id} className="flex flex-col items-start gap-2 py-3 first:pt-0">
            <p className="font-[650] wrap-anywhere">
              {draft.game.team}: {gameTitle(draft.game)}, {dayName(day(draft.game.starts_at))}
            </p>
            <p>{why[draft.why]()}</p>
            {draft.verdicts.map(
              (verdict, at) =>
                verdict.colour === "red" && (
                  <div key={at} className="flex flex-col gap-1">
                    <Hint>{calendarTexts.suggestion(at + 1)}</Hint>
                    <SuggestionVerdict verdict={verdict} />
                  </div>
                ),
            )}
            <Button variant="secondary" size="sm" onClick={() => onRemove(draft)}>
              {calendarTexts.removeThisDraft}
            </Button>
          </li>
        ))}
      </ul>
    </div>
  );
}

interface ToAskProps {
  client: TilePageProps["client"];
  moduleId: string;
  drafts: Draft[];
  onOpen: (game: CalendarEvent) => void;
  /** Drafts were sent or removed. */
  onChanged: () => void;
}

/**
 * The reader's drafts and Send request, and what came of it; for the handler,
 * Send to coaches below.
 */
export function ToAsk({ client, moduleId, drafts, onOpen, onChanged }: ToAskProps) {
  const [waiting, setWaiting] = useState(false);
  const [sentTo, setSentTo] = useState<string | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const [blocked, setBlocked] = useState<Blocked[]>([]);
  const [removing, setRemoving] = useState<Blocked | null>(null);
  // A draft that has been removed elsewhere since is no longer in the way
  const inTheWay = blocked.filter((one) => drafts.some((draft) => draft.id === one.id));
  const sent = sentTo === null ? "" : calendarTexts.requestSent(sentTo);
  // Where the focus goes when the drafts are sent, and Send request with them.
  // What was sent is then read as the box's name, and is not said besides
  const outcome = useRef<HTMLDivElement>(null);
  const [toBox, setToBox] = useState(false);
  useEffect(() => {
    if (toBox) outcome.current?.focus();
  }, [toBox]);

  async function send(button: HTMLElement) {
    setWaiting(true);
    setSentTo(null);
    setToBox(false);
    setRefused(null);
    setBlocked([]);
    try {
      const answer = await client.postModule<Answer>(moduleId, "/games/requests/send", {});
      if ("blocked" in answer) setBlocked(answer.blocked);
      else {
        // Not from one who has moved on since the press
        setToBox([button, document.body].some((here) => here === document.activeElement));
        setSentTo(answer.to);
      }
      onChanged();
    } catch (error) {
      setRefused(sendRefusal(error));
    }
    setWaiting(false);
  }

  async function remove({ id }: Blocked) {
    setRemoving(null);
    setRefused(null);
    try {
      await removeDraft(client, moduleId, id);
      setBlocked((now) => now.filter((one) => one.id !== id));
      onChanged();
    } catch {
      setRefused(calendarTexts.draftNotRemoved);
    }
  }

  return (
    <>
      {/* There from the start, so that a screen reader hears it fill */}
      <p role="status" className="sr-only">
        {!toBox && sent}
      </p>
      {sent && (
        <div ref={outcome} tabIndex={-1} role="group" aria-label={toBox ? sent : undefined}>
          <Panel>
            <p aria-hidden>{sent}</p>
          </Panel>
        </div>
      )}
      {drafts.length > 0 && (
        <DraftList drafts={drafts} onOpen={onOpen}>
          {inTheWay.length > 0 && <BlockedDrafts blocked={inTheWay} onRemove={setRemoving} />}
          {refused && <Message>{refused}</Message>}
          <div className="flex flex-col items-start gap-2">
            <Hint>{calendarTexts.sendHint}</Hint>
            <Button
              aria-disabled={waiting}
              aria-busy={waiting}
              onClick={(event) => void send(event.currentTarget)}
            >
              {calendarTexts.sendRequest}
            </Button>
          </div>
        </DraftList>
      )}
      {/* The drafts are read again after each answer to a request */}
      <SendToCoaches client={client} moduleId={moduleId} read={drafts} />
      {removing && (
        <RemoveQuestion
          game={removing.game}
          onConfirm={() => void remove(removing)}
          onCancel={() => setRemoving(null)}
        />
      )}
    </>
  );
}
