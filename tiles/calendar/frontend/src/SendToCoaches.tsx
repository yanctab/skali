import { ApiError } from "@skali/client";
import {
  Button,
  Checkbox,
  Hint,
  Message,
  Panel,
  RequestMark,
  SectionTitle,
  focusWhenGone,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useRef, useState } from "react";
import {
  requestMarks,
  sendToCoaches,
  type Sent,
  type SentRequest,
  type SentToCoaches,
} from "./requests";
import { clock, day, dayName, gameTitle } from "./schedule";
import { calendarTexts } from "./texts";

interface CoachesPicksProps {
  requests: SentRequest[];
  ticked: Set<number>;
  onTick: (id: number) => void;
}

/** A tick for each game with something to tell since it was last sent to the coaches. */
export function CoachesPicks({ requests, ticked, onTick }: CoachesPicksProps) {
  return (
    <ul className="flex flex-col divide-y divide-border">
      {requests
        .filter((request) => request.to_send)
        .map((request) => {
          const { id, game } = request;
          const when = dayName(day(game.starts_at));
          return (
            <li key={id} className="flex flex-wrap items-center justify-between gap-x-3 py-1">
              <Checkbox
                checked={ticked.has(id)}
                onChange={() => onTick(id)}
                label={
                  <>
                    <span className={request.removed ? "text-muted line-through" : ""}>
                      {`${game.team}: ${gameTitle(game)}, ${when} ${clock(game.starts_at)}`}
                    </span>
                    {request.removed && `, ${calendarTexts.removedSuffix}`}
                  </>
                }
              />
              <RequestMark {...requestMarks([request])[game.id]!} />
            </li>
          );
        })}
    </ul>
  );
}

const why = {
  no_user: (name: string) => calendarTexts.whyNoUser(name),
  no_address: (name: string) => calendarTexts.whyNoAddress(name),
  failed: (name: string) => calendarTexts.whyFailed(name),
};

/** How many got mail, and who got none and why. */
export function CoachesOutcome({ done }: { done: SentToCoaches }) {
  const { mailed, without_mail } = done;
  return (
    <div className="flex flex-col gap-2">
      <p>{calendarTexts.sentToCoaches(mailed)}</p>
      {without_mail.length > 0 && (
        <>
          <SectionTitle as="h3">{calendarTexts.gotNoMail}</SectionTitle>
          <ul className="flex flex-col wrap-anywhere">
            {without_mail.map(({ name, why: reason }, at) => (
              <li key={at}>{why[reason](name)}</li>
            ))}
          </ul>
        </>
      )}
      {without_mail.some((one) => one.why === "failed") && (
        <Message>{calendarTexts.someMailsFailed}</Message>
      )}
    </div>
  );
}

const refusals: Record<string, () => string> = {
  mail_failed: () => calendarTexts.coachesMailFailed,
  request_unchanged: () => calendarTexts.coachesUnchanged,
};

interface SendToCoachesProps {
  client: TilePageProps["client"];
  moduleId: string;
  /** The requests are read again when this changes. */
  read: unknown;
}

/** The handler's ticks and Send to coaches, and what came of it. Nothing to others. */
export function SendToCoaches({ client, moduleId, read }: SendToCoachesProps) {
  const [requests, setRequests] = useState<SentRequest[]>([]);
  const [ticked, setTicked] = useState(new Set<number>());
  const [done, setDone] = useState<SentToCoaches | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [sends, setSends] = useState(0);
  // Where the focus goes when the last game is sent, and the button with it
  const outcome = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let current = true;
    client.readModule<Sent>(moduleId, "/games/requests/sent").then(
      (answer) => {
        if (current) setRequests(answer.handles ? answer.requests : []);
      },
      // The page says that the requests could not be read
      () => {},
    );
    return () => {
      current = false;
    };
  }, [client, moduleId, read, sends]);

  const offered = requests.filter((request) => request.to_send);

  function tick(id: number) {
    const now = new Set(ticked);
    if (!now.delete(id)) now.add(id);
    setTicked(now);
    setRefused(null);
  }

  async function send(button: HTMLElement) {
    const ids = offered.filter(({ id }) => ticked.has(id)).map(({ id }) => id);
    if (ids.length === 0) {
      setRefused(calendarTexts.nothingTicked);
      return;
    }
    setWaiting(true);
    setRefused(null);
    setDone(null);
    try {
      const answer = await sendToCoaches(client, moduleId, ids);
      focusWhenGone(button, () => [outcome.current]);
      setDone(answer);
      setTicked(new Set());
    } catch (error) {
      const reason = error instanceof ApiError ? (error.reason ?? "") : "";
      setRefused(refusals[reason]?.() ?? calendarTexts.coachesSendFailed);
    }
    setSends((count) => count + 1);
    setWaiting(false);
  }

  if (offered.length === 0 && !done) return null;
  return (
    <Panel>
      <div className="flex flex-col gap-4">
        <div>
          <SectionTitle as="h2">{calendarTexts.sendToCoaches}</SectionTitle>
          {offered.length > 0 && <Hint>{calendarTexts.sendToCoachesHint}</Hint>}
        </div>
        <div ref={outcome} tabIndex={-1} role="status">
          {done && <CoachesOutcome done={done} />}
        </div>
        {offered.length > 0 && (
          <>
            <CoachesPicks requests={offered} ticked={ticked} onTick={tick} />
            {refused && <Message>{refused}</Message>}
            <div>
              <Button
                aria-disabled={waiting}
                onClick={(event) => {
                  if (!waiting) void send(event.currentTarget);
                }}
              >
                {calendarTexts.sendToCoaches}
              </Button>
            </div>
          </>
        )}
      </div>
    </Panel>
  );
}
