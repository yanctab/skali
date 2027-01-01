import {
  Button,
  ConfirmDialog,
  Message,
  RequestMark,
  SectionTitle,
  type TilePageProps,
} from "@skali/kit";
import { Fragment, useState, type ReactNode } from "react";
import { line } from "./DraftList";
import { HandlerActions } from "./HandlerActions";
import { isOpen, requestMarks, takeBack, type SentRequest } from "./requests";
import { day, dayName, gameTitle } from "./schedule";
import { calendarTexts } from "./texts";

interface RequestsProps {
  client: TilePageProps["client"];
  moduleId: string;
  /** Those of the game that is shown. */
  requests: SentRequest[];
  /** The reader handles the requests. */
  handles: boolean;
  /** A request was answered or taken back. */
  onChanged: () => void;
}

/**
 * The requests of a game, in its details: where each stands, what was asked and
 * answered, and what the reader may do with it. The newest first.
 */
export function RequestsOfGame({ requests, ...rest }: RequestsProps) {
  // Said here: the request it was said of is gone with its facts
  const [unmailed, setUnmailed] = useState(false);
  if (requests.length === 0 && !unmailed) return null;
  return (
    <div className="flex flex-col gap-4">
      {unmailed && <p role="status">{calendarTexts.takenBackUnmailed}</p>}
      {[...requests]
        .sort((a, b) => b.id - a.id)
        .map((request) => (
          <OneRequest key={request.id} request={request} onUnmailed={setUnmailed} {...rest} />
        ))}
    </div>
  );
}

type OneProps = Omit<RequestsProps, "requests"> & {
  request: SentRequest;
  onUnmailed: (unmailed: boolean) => void;
};

function OneRequest(props: OneProps) {
  const { client, moduleId, request, handles, onChanged, onUnmailed } = props;
  const { details } = request;
  const rows: [string, ReactNode][] = details
    ? [
        [calendarTexts.askedBy, details.requester],
        [
          calendarTexts.suggested,
          <ol className="list-decimal pl-5">
            {details.suggestions.map((suggestion, index) => (
              <li key={index}>{line(suggestion)}</li>
            ))}
          </ol>,
        ],
        [calendarTexts.comment, details.comment],
        [calendarTexts.newSuggestion, details.offer && line(details.offer)],
        [calendarTexts.handlerComment, details.answer],
      ]
    : [];
  return (
    <section className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <SectionTitle as="h3">{calendarTexts.requestTitle}</SectionTitle>
        <RequestMark {...requestMarks([request])[request.game.id]!} />
      </div>
      {details && (
        <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2">
          {rows.map(
            ([name, value]) =>
              value && (
                <Fragment key={name}>
                  <dt className="text-muted">{name}</dt>
                  <dd>{value}</dd>
                </Fragment>
              ),
          )}
        </dl>
      )}
      {handles && (
        <HandlerActions
          client={client}
          moduleId={moduleId}
          request={request}
          onChanged={onChanged}
        />
      )}
      {details?.mine && isOpen(request) && (
        <TakeBack {...{ client, moduleId, request, onChanged, onUnmailed }} />
      )}
    </section>
  );
}

type TakeBackProps = Pick<OneProps, "client" | "moduleId" | "request" | "onChanged" | "onUnmailed">;

/** Takes the reader's own request back, after a question: it is deleted. */
function TakeBack(props: TakeBackProps) {
  const { client, moduleId, request, onChanged, onUnmailed } = props;
  const [asked, setAsked] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [failed, setFailed] = useState(false);
  const { game } = request;

  async function confirm() {
    setAsked(false);
    setFailed(false);
    setWaiting(true);
    try {
      onUnmailed(!(await takeBack(client, moduleId, request.id)));
    } catch {
      setFailed(true);
    }
    setWaiting(false);
    // Also after a refusal: the handler may have answered it meanwhile
    onChanged();
  }

  return (
    <div className="flex flex-col items-start gap-2">
      {failed && <Message>{calendarTexts.takeBackFailed}</Message>}
      <Button variant="quiet" aria-disabled={waiting} onClick={() => setAsked(true)}>
        {calendarTexts.takeBack}
      </Button>
      {asked && (
        <ConfirmDialog
          destructive
          confirmLabel={calendarTexts.takeBack}
          onConfirm={() => void confirm()}
          onCancel={() => setAsked(false)}
        >
          {calendarTexts.askTakeBack(gameTitle(game), dayName(day(game.starts_at)))}
        </ConfirmDialog>
      )}
    </div>
  );
}
