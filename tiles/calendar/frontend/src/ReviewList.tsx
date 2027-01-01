import {
  Badge,
  Button,
  Checkbox,
  ConfirmDialog,
  Hint,
  LeadNote,
  Message,
  Panel,
  RequestMark,
  Row,
  RowList,
  SectionTitle,
  focusWhenGone,
  inWords,
  rowsBeside,
  type TilePageProps,
} from "@skali/kit";
import { useRef, useState } from "react";
import { closeRequests, keepOpen, requestMarks, type SentRequest } from "./requests";
import { clock, day, dayName, gameTitle, type CalendarEvent } from "./schedule";
import { calendarTexts } from "./texts";

/** The handler's boxes on the Game schedule: any ticked one lists its requests. */
export interface Reviewing {
  toReview: boolean;
  removed: boolean;
}

export const noReview: Reviewing = { toReview: false, removed: false };

/** What the sync did to the game. */
function change({ removed, game, agreed_at }: SentRequest): string {
  if (removed) return calendarTexts.removedFromCalendar;
  const when = [dayName(day(game.starts_at)), clock(game.starts_at)] as const;
  if (!agreed_at) return calendarTexts.movedTo(...when);
  return Date.parse(agreed_at) === Date.parse(game.starts_at)
    ? calendarTexts.movedAsAgreed(...when)
    : calendarTexts.movedNotAsAgreed(...when);
}

interface ReviewRowsProps {
  /** Moved or removed games, the earliest first. */
  requests: SentRequest[];
  ticked: Set<number>;
  onTick: (id: number) => void;
  onClose: (request: SentRequest, button: HTMLElement) => void;
  onKeep: (request: SentRequest, button: HTMLElement) => void;
  onOpen: (game: CalendarEvent) => void;
}

/**
 * A row for each request, a removed game struck through. One that is to review
 * can be ticked, closed and kept open; one that is kept open only closed.
 */
export function ReviewRows(props: ReviewRowsProps) {
  const { requests, ticked, onTick, onClose, onKeep, onOpen } = props;
  return (
    <RowList>
      {requests.map((request) => {
        const { id, game, removed, review } = request;
        const what = <span className="sr-only"> {`${game.team}: ${gameTitle(game)}`}</span>;
        return (
          <Row
            key={id}
            focusTarget
            struck={removed}
            request={requestMarks([request])[game.id]}
            lead={
              <>
                {inWords(day(game.starts_at), { day: "numeric", month: "short" })}
                <LeadNote>{clock(game.starts_at)}</LeadNote>
              </>
            }
            title={gameTitle(game)}
            onOpen={removed ? undefined : () => onOpen(game)}
            marks={
              <>
                <Badge>{game.team}</Badge>
                {/* Where the request stands, beside that it is to review */}
                {review && (
                  <RequestMark {...requestMarks([{ ...request, review: undefined }])[game.id]!} />
                )}
              </>
            }
          >
            <p className="font-semibold text-text">{change(request)}</p>
            {/* Above the row, which is a button of its own where it opens */}
            <div className="relative flex w-fit max-w-full flex-wrap items-center gap-x-3 gap-y-1">
              {review && (
                <Checkbox
                  checked={ticked.has(id)}
                  onChange={() => onTick(id)}
                  label={
                    <>
                      {calendarTexts.tickToClose}
                      {what}
                    </>
                  }
                />
              )}
              {review && (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={(event) => onKeep(request, event.currentTarget)}
                >
                  {calendarTexts.keepOpen}
                  {what}
                </Button>
              )}
              <Button
                variant="quiet"
                size="sm"
                onClick={(event) => onClose(request, event.currentTarget)}
              >
                {calendarTexts.closeOne}
                {what}
              </Button>
            </div>
          </Row>
        );
      })}
    </RowList>
  );
}

interface CloseQuestionProps {
  /** What Close or Close all ticked would close. */
  requests: SentRequest[];
  onConfirm: () => void;
  onCancel: () => void;
}

/**
 * The question Close and Close all ticked ask first, as Close request in the
 * game's details does. Cancel closes nothing.
 */
export function CloseQuestion({ requests, onConfirm, onCancel }: CloseQuestionProps) {
  const [one] = requests;
  const several = requests.length > 1;
  return (
    <ConfirmDialog
      destructive
      confirmLabel={several ? calendarTexts.closeTheRequests : calendarTexts.closeRequest}
      onConfirm={onConfirm}
      onCancel={onCancel}
    >
      {several || !one
        ? calendarTexts.askCloseTicked(requests.length)
        : calendarTexts.askClose(gameTitle(one.game), dayName(day(one.game.starts_at)))}
    </ConfirmDialog>
  );
}

/** What a Close or Close all ticked waits for an answer to close, and its button. */
interface Asked {
  ids: number[];
  from: HTMLElement;
}

interface ReviewListProps {
  client: TilePageProps["client"];
  moduleId: string;
  /** The sent requests, as the handler reads them. */
  requests: SentRequest[];
  show: Reviewing;
  onChanged: () => void;
  onOpen: (game: CalendarEvent) => void;
}

/** What is to review and what is removed, by the ticked boxes, with what to do. */
export function ReviewList(props: ReviewListProps) {
  const { client, moduleId, requests, show, onChanged, onOpen } = props;
  const [ticked, setTicked] = useState(new Set<number>());
  const [refused, setRefused] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [asked, setAsked] = useState<Asked | null>(null);
  // Where the focus goes when the last row goes
  const heading = useRef<HTMLDivElement>(null);
  const shown = requests.filter(
    (request) => (show.toReview && request.review) || (show.removed && request.removed),
  );
  const toReview = shown.filter((request) => request.review);

  function tick(id: number) {
    const now = new Set(ticked);
    if (!now.delete(id)) now.add(id);
    setTicked(now);
    setRefused(null);
  }

  async function change(from: HTMLElement, write: () => Promise<void>) {
    if (waiting) return;
    const beside = rowsBeside(from);
    focusWhenGone(from, () => [...beside, heading.current]);
    setWaiting(true);
    setRefused(null);
    try {
      await write();
    } catch {
      setRefused(calendarTexts.closeFailed);
    }
    setWaiting(false);
    // Also after a refusal: another handler may have closed it
    onChanged();
  }

  function closeTicked(button: HTMLElement) {
    const ids = toReview.filter(({ id }) => ticked.has(id)).map(({ id }) => id);
    if (ids.length === 0) {
      setRefused(calendarTexts.nothingTicked);
      return;
    }
    setRefused(null);
    setAsked({ ids, from: button });
  }

  function closeAsked({ ids, from }: Asked) {
    setAsked(null);
    void change(from, () => closeRequests(client, moduleId, ids));
  }

  const empty = show.toReview ? calendarTexts.nothingToReview : calendarTexts.noRemovedGames;
  return (
    <Panel>
      <div className="flex flex-col gap-4">
        <div ref={heading} tabIndex={-1}>
          <SectionTitle as="h2">
            {show.toReview ? calendarTexts.toReview : calendarTexts.removedGames}
          </SectionTitle>
          <Hint>{show.toReview ? calendarTexts.toReviewHint : calendarTexts.removedHint}</Hint>
        </div>
        {refused && <Message>{refused}</Message>}
        {shown.length === 0 ? (
          <p>{empty}</p>
        ) : (
          <ReviewRows
            requests={shown}
            ticked={ticked}
            onTick={tick}
            onClose={(request, button) => {
              if (!waiting) setAsked({ ids: [request.id], from: button });
            }}
            onKeep={(request, button) =>
              void change(button, () => keepOpen(client, moduleId, request.id))
            }
            onOpen={onOpen}
          />
        )}
        {toReview.length > 0 && (
          <div>
            <Button aria-disabled={waiting} onClick={(event) => closeTicked(event.currentTarget)}>
              {calendarTexts.closeTicked}
            </Button>
          </div>
        )}
        {asked && (
          <CloseQuestion
            requests={shown.filter(({ id }) => asked.ids.includes(id))}
            onConfirm={() => closeAsked(asked)}
            onCancel={() => setAsked(null)}
          />
        )}
      </div>
    </Panel>
  );
}
