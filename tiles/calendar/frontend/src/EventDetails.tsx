import {
  Badge,
  Button,
  ColourDot,
  ConfirmDialog,
  DetailPane,
  Hint,
  Message,
  PlainText,
  dayAndTime,
  lastDay,
  type TeamColour,
  type TilePageProps,
} from "@skali/kit";
import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";
import { ChangingGameClashes, type AsideMethod } from "./Clashes";
import { GameGroup } from "./Group";
import type { Changes } from "./eventFields";
import {
  clock,
  day,
  dayInText,
  dayName,
  kindName,
  type CalendarEvent,
  type Clashes,
  type TeamColours,
} from "./schedule";
import { calendarTexts } from "./texts";

/**
 * An event's description, which no list has, read through the routes of the
 * tile whose page asks. Empty when there is none, and for a visitor, whom the
 * routes answer as for an event without one.
 */
export async function readDescription(
  client: TilePageProps["client"],
  moduleId: string,
  prefix: string,
  id: number,
): Promise<string> {
  const path = `${prefix}/events/${id}/description`;
  return (await client.readModule<{ description: string }>(moduleId, path)).description;
}

interface FactsProps {
  event: CalendarEvent;
  /** Empty while it is read, and when there is none. */
  description: string;
  /** The description could not be read. */
  failed?: boolean;
  /** Given to those who may change the events added in skali. */
  changes?: Changes;
  /** The focus goes to Delete, as when a delete asked from here was cancelled. */
  focusDelete?: boolean;
  /** The focus goes to Edit, as when the form it opened has closed. */
  focusEdit?: boolean;
  colours?: TeamColours;
  /** Given where clashes are checked, once they are read. */
  clashes?: Clashes | null;
  /** Opens the other game of a clash. */
  onShow?: (game: CalendarEvent) => void;
  /** Sets a clashing pair aside, or brings it back. */
  onAside?: (method: AsideMethod, one: number, other: number) => Promise<void>;
  /** The focus goes to the facts, as when another game was asked for from them. */
  focusFacts?: boolean;
  /** What may be asked about the event, shown with its facts. */
  asking?: (event: CalendarEvent) => ReactNode;
}

interface EventDetailsProps extends Omit<FactsProps, "event" | "description" | "failed"> {
  /** The one that is opened; null when none is. */
  event: CalendarEvent | null;
  /** Reads the description of the event with an id. */
  read: (id: number) => Promise<string>;
  onClose: () => void;
  /** Asked before the pane closes: true keeps it open. */
  holds?: () => boolean;
  /** The event's form, shown in place of its facts while it is edited. */
  editing?: { title: string; form: ReactNode } | null;
  /** What stands beside the calendar while no event is opened. */
  aside?: ReactNode;
  /** The calendar it is read beside. */
  children: ReactNode;
}

/** When it is: a day with its times, or from one day to another. */
function when(event: CalendarEvent): [string, ReactNode][] {
  const first = day(event.starts_at);
  const last = lastDay(event.starts_at, event.ends_at);
  if (event.all_day) {
    const days = first === last ? dayName(first) : `${dayName(first)} – ${dayInText(last)}`;
    return [
      [calendarTexts.day, days],
      [calendarTexts.time, calendarTexts.allDay],
    ];
  }
  if (first !== last) {
    return [
      [calendarTexts.starts, dayAndTime(dayName(first), clock(event.starts_at), ", ")],
      [calendarTexts.ends, dayAndTime(dayName(last), clock(event.ends_at), ", ")],
    ];
  }
  return [
    [calendarTexts.day, dayName(first)],
    [calendarTexts.starts, clock(event.starts_at)],
    [calendarTexts.ends, clock(event.ends_at)],
  ];
}

/**
 * The calendar, with one event of it read closer: beside it on a wide screen,
 * and as a sheet on a narrow one. Its description is read as it opens. It is
 * edited there too.
 */
export function EventDetails(props: EventDetailsProps) {
  const { event, read, editing, onClose, holds, aside, children, ...facts } = props;
  return (
    <DetailPane
      open={event !== null}
      title={editing?.title ?? event?.title ?? ""}
      onClose={onClose}
      holds={holds}
      aside={aside}
      // One of its own for each event, so that the next one takes over nothing
      detail={
        event &&
        (editing ? (
          editing.form
        ) : (
          <OpenedFacts key={event.id} event={event} read={read} {...facts} />
        ))
      }
    >
      {children}
    </DetailPane>
  );
}

/** Asked before the pane closes on a form with something typed in it. */
export function UnsavedQuestion({
  title,
  onDiscard,
  onKeep,
}: {
  title: string;
  onDiscard: () => void;
  onKeep: () => void;
}) {
  return (
    <ConfirmDialog
      destructive
      confirmLabel={calendarTexts.discard}
      onConfirm={onDiscard}
      onCancel={onKeep}
    >
      {calendarTexts.askDiscard(title)}
    </ConfirmDialog>
  );
}

type OpenedFactsProps = Omit<FactsProps, "description" | "failed"> &
  Pick<EventDetailsProps, "read">;

/** The facts of an event that was opened: its description is read now. */
function OpenedFacts({ read, ...props }: OpenedFactsProps) {
  const [description, setDescription] = useState("");
  const [failed, setFailed] = useState(false);
  const { id } = props.event;
  useEffect(() => {
    read(id).then(setDescription, () => setFailed(true));
  }, [read, id]);
  return <EventFacts {...props} description={description} failed={failed} />;
}

/** A team's name with its colour, which stays on its line. */
function Team({ name, colour }: { name: string; colour?: TeamColour }) {
  return (
    <span className="flex gap-1.5">
      {colour && (
        <span className="flex h-lh shrink-0 items-center">
          <ColourDot colour={colour} />
        </span>
      )}
      <span className="min-w-0">{name}</span>
    </span>
  );
}

/** The answer to the tag: what the event is. */
function MarkGame({ event, onMark }: { event: CalendarEvent; onMark: Changes["onMark"] }) {
  // One answer only: a second press would be refused. Holds the answer given
  const [marking, setMarking] = useState<boolean | null>(null);
  function mark(game: boolean) {
    setMarking(game);
    void onMark(event, game).finally(() => setMarking(null));
  }
  return (
    <div className="flex flex-col gap-2">
      <Hint>{calendarTexts.markHint(event.home ?? "", event.away ?? "")}</Hint>
      <div className="flex flex-wrap gap-2">
        <Button
          aria-disabled={marking !== null}
          aria-busy={marking === true}
          onClick={() => mark(true)}
        >
          {calendarTexts.markGame}
        </Button>
        <Button
          variant="secondary"
          aria-disabled={marking !== null}
          aria-busy={marking === false}
          onClick={() => mark(false)}
        >
          {calendarTexts.markNotGame}
        </Button>
      </div>
    </div>
  );
}

/** What a marked event was marked as, which can be taken back. */
function TakeBackMark({ event, onMark }: { event: CalendarEvent; onMark: Changes["onMark"] }) {
  const [taking, setTaking] = useState(false);
  return (
    <div className="flex flex-col items-start gap-2">
      <Hint>{calendarTexts.markedAs(event.kind === "cup")}</Hint>
      <Button
        variant="secondary"
        // Once only: a waiting button takes no press
        aria-disabled={taking}
        aria-busy={taking}
        onClick={() => {
          setTaking(true);
          void onMark(event, null).finally(() => setTaking(false));
        }}
      >
        {calendarTexts.takeBackMark}
      </Button>
    </div>
  );
}

/** All that is shown of an event, with its description under the rows. */
export function EventFacts(props: FactsProps) {
  const { event, description, failed, changes, focusDelete, focusEdit, colours } = props;
  const { clashes, onShow, onAside, focusFacts, asking } = props;
  const cancelled = event.status === "cancelled";
  const gathers = !cancelled && !event.all_day && event.gathers_at !== event.starts_at;
  // A tag is a question to those who can answer it
  const toMark = event.maybe_game ? changes : undefined;
  const toTakeBack = event.marked ? changes : undefined;
  // Who plays is not said before it is known to be a game
  const game = !event.maybe_game;
  // Only what was added in skali can be changed
  const own = event.origin === "manual" ? changes : undefined;
  const deleteButton = useRef<HTMLButtonElement>(null);
  // After the pane or the sheet has opened, which takes the focus itself
  useEffect(() => {
    if (focusDelete) deleteButton.current?.focus();
  }, [focusDelete]);
  const top = useRef<HTMLDivElement>(null);
  // The button that asked for this game is gone with the one it was in, and so
  // is the button that marked it or took the mark back
  useEffect(() => {
    if (focusFacts) top.current?.focus();
  }, [focusFacts, event.maybe_game]);
  const rows: [string, ReactNode][] = [
    [calendarTexts.team, event.team && <Team name={event.team} colour={colours?.[event.team]} />],
    [calendarTexts.homeTeam, game && event.home],
    [calendarTexts.awayTeam, game && event.away],
    [calendarTexts.coaches, clashes?.coaches[event.team]?.join(", ")],
    [
      calendarTexts.status,
      cancelled ? <Badge tone="danger">{calendarTexts.cancelled}</Badge> : calendarTexts.scheduled,
    ],
    ...when(event),
    [calendarTexts.gathering, gathers && clock(event.gathers_at)],
    [calendarTexts.venue, event.venue],
    [calendarTexts.series, event.series],
    [
      calendarTexts.source,
      event.origin === "manual" ? calendarTexts.addedInSkali : calendarTexts.imported,
    ],
  ];
  return (
    <>
      <div ref={top} tabIndex={-1} className="flex flex-wrap gap-2">
        <Badge>{kindName(event.kind)}</Badge>
        {toMark && <Badge tone="accent">{calendarTexts.maybeGame}</Badge>}
      </div>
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
      {clashes?.group && onShow && (
        <GameGroup event={event} group={clashes.group} onShow={onShow} />
      )}
      {clashes && onShow && (
        <ChangingGameClashes event={event} clashes={clashes} onShow={onShow} onAside={onAside} />
      )}
      {toMark && <MarkGame event={event} onMark={toMark.onMark} />}
      {toTakeBack && <TakeBackMark event={event} onMark={toTakeBack.onMark} />}
      {asking?.(event)}
      {description && <PlainText>{description}</PlainText>}
      {failed && <Message>{calendarTexts.descriptionFailed}</Message>}
      {own && (
        <div className="flex gap-2">
          <Button variant="secondary" autoFocus={focusEdit} onClick={() => own.onEdit(event)}>
            {calendarTexts.edit}
          </Button>
          {/* Away from the one that is used most */}
          <span className="ml-auto">
            <Button ref={deleteButton} variant="quiet" onClick={() => own.onDelete(event)}>
              {calendarTexts.delete}
            </Button>
          </span>
        </div>
      )}
    </>
  );
}
