import { Badge, Button, Dialog, Message, PlainText, lastDay, type TilePageProps } from "@skali/kit";
import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";
import type { Changes } from "./eventFields";
import { clock, day, dayName, kindTones, type CalendarEvent } from "./schedule";
import { calendarTexts } from "./texts";

/**
 * An event's description, which no list has, read through the routes of the
 * tile whose page asks. Empty when there is none, or none for this reader.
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

interface EventDetailsProps {
  event: CalendarEvent;
  /** Empty while it is read, and when there is none. */
  description: string;
  /** The description could not be read. */
  failed?: boolean;
  /** Given to those who may change the events added in skali. */
  changes?: Changes;
  /** The focus goes to Delete, as when a delete asked from here was cancelled. */
  focusDelete?: boolean;
  onClose: () => void;
}

const kindName = (kind: CalendarEvent["kind"]) =>
  ({
    match: calendarTexts.kindMatch,
    cup: calendarTexts.kindCup,
    practice: calendarTexts.kindPractice,
    event: calendarTexts.kindEvent,
  })[kind];

/** When it is: a day with its times, or from one day to another. */
function when(event: CalendarEvent): [string, ReactNode][] {
  const first = day(event.starts_at);
  const last = lastDay(event.starts_at, event.ends_at);
  if (event.all_day) {
    const days = first === last ? dayName(first) : `${dayName(first)} – ${dayName(last)}`;
    return [
      [calendarTexts.day, days],
      [calendarTexts.time, calendarTexts.allDay],
    ];
  }
  if (first !== last) {
    return [
      [calendarTexts.starts, `${dayName(first)}, ${clock(event.starts_at)}`],
      [calendarTexts.ends, `${dayName(last)}, ${clock(event.ends_at)}`],
    ];
  }
  return [
    [calendarTexts.day, dayName(first)],
    [calendarTexts.starts, clock(event.starts_at)],
    [calendarTexts.ends, clock(event.ends_at)],
  ];
}

/** Everything about one event, over the page it was opened from. */
export function EventDetails({
  event,
  description,
  failed,
  changes,
  focusDelete,
  onClose,
}: EventDetailsProps) {
  const cancelled = event.status === "cancelled";
  const gathers = !cancelled && !event.all_day && event.gathers_at !== event.starts_at;
  // Only what was added in skali can be changed
  const own = event.origin === "manual" ? changes : undefined;
  const deleteButton = useRef<HTMLButtonElement>(null);
  // After the dialog has opened, which puts the focus on its first button
  useEffect(() => {
    if (focusDelete) deleteButton.current?.focus();
  }, [focusDelete]);
  const rows: [string, ReactNode][] = [
    [calendarTexts.team, event.team],
    [calendarTexts.homeTeam, event.home],
    [calendarTexts.awayTeam, event.away],
    [calendarTexts.series, event.series],
    ...when(event),
    [calendarTexts.gathering, gathers && clock(event.gathers_at)],
    [calendarTexts.venue, event.venue],
    [calendarTexts.description, description && <PlainText>{description}</PlainText>],
    [
      calendarTexts.source,
      event.origin === "manual" ? calendarTexts.addedInSkali : calendarTexts.imported,
    ],
  ];
  return (
    <Dialog title={event.title} onClose={onClose}>
      <div className="flex flex-wrap gap-2">
        {cancelled && <Badge tone="danger">{calendarTexts.cancelled}</Badge>}
        <Badge tone={kindTones[event.kind]}>{kindName(event.kind)}</Badge>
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
      {failed && <Message>{calendarTexts.descriptionFailed}</Message>}
      {own && (
        <div className="flex gap-2">
          <Button variant="secondary" onClick={() => own.onEdit(event)}>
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
    </Dialog>
  );
}

type OpenedEventProps = Omit<EventDetailsProps, "description" | "failed"> & {
  /** Reads the description of the event with an id. */
  read: (id: number) => Promise<string>;
};

/** The details of an event that was opened: its description is read now. */
export function OpenedEvent({ read, ...props }: OpenedEventProps) {
  const [description, setDescription] = useState("");
  const [failed, setFailed] = useState(false);
  const { id } = props.event;
  useEffect(() => {
    read(id).then(setDescription, () => setFailed(true));
  }, [read, id]);
  return <EventDetails {...props} description={description} failed={failed} />;
}
