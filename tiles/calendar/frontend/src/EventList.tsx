import {
  Badge,
  Button,
  LeadNote,
  Panel,
  Row,
  RowList,
  SectionTitle,
  lastDay,
  type ClashKind,
  type EventRequest,
  type TeamColour,
} from "@skali/kit";
import type { Changes } from "./eventFields";
import type { Noun } from "./query";
import {
  byDay,
  clock,
  day,
  dayName,
  gameTitle,
  kindName,
  type CalendarEvent,
  type ClashMarks,
  type GameNotes,
  type TeamColours,
} from "./schedule";
import { calendarTexts } from "./texts";

interface EventListProps {
  /** The earliest first. */
  events: CalendarEvent[];
  colours?: TeamColours;
  /** The mark of each game that clashes. */
  marks?: ClashMarks;
  /** What else is said of a game. */
  notes?: GameNotes;
  /** Where the request of each game stands. */
  requests?: Record<number, EventRequest>;
  /** What they are called; events without it. */
  noun?: Noun;
  /** Whether there are events after these. */
  more: boolean;
  /** Whether there may be events before these. */
  earlier: boolean;
  onEarlier: () => void;
  onMore: () => void;
  /** Given to those who may change the events added in skali. */
  changes?: Changes;
  /** A row was opened. */
  onOpen?: (event: CalendarEvent) => void;
  /** The level of the days' headings: under a heading of its own they are `h3`. */
  headings?: "h2" | "h3";
}

/** The list view: the events day by day, each row led by its time. */
export function EventList({
  events,
  colours,
  marks,
  notes,
  requests,
  noun = "events",
  more,
  earlier,
  onEarlier,
  onMore,
  changes,
  onOpen,
  headings = "h2",
}: EventListProps) {
  return (
    <div data-events className="flex flex-col gap-6">
      {earlier && (
        <div>
          <Button variant="quiet" size="sm" onClick={onEarlier}>
            {calendarTexts.earlier}
          </Button>
        </div>
      )}
      {byDay(events).map(([date, onThatDay]) => (
        <section key={date} className="flex flex-col gap-2">
          <SectionTitle as={headings}>{dayName(date)}</SectionTitle>
          <Panel>
            <RowList>
              {onThatDay.map((event) => (
                <EventRow
                  key={event.id}
                  event={event}
                  colour={colours?.[event.team]}
                  clash={marks?.[event.id]}
                  note={notes?.[event.id]}
                  request={requests?.[event.id]}
                  changes={changes}
                  onOpen={onOpen}
                />
              ))}
            </RowList>
          </Panel>
        </section>
      ))}
      {more && (
        <div>
          <Button variant="secondary" onClick={onMore}>
            {noun === "games" ? calendarTexts.laterGames : calendarTexts.laterEvents}
          </Button>
        </div>
      )}
    </div>
  );
}

type EventRowProps = Pick<EventListProps, "changes" | "onOpen"> & {
  event: CalendarEvent;
  colour?: TeamColour;
  clash?: ClashKind;
  note?: string;
  request?: EventRequest;
};

function EventRow(props: EventRowProps) {
  const { event, colour, clash, note, onOpen } = props;
  // An outline stands for its game, which is opened and changed in its own row
  const { moved } = event;
  const request = moved ? { state: "accepted" as const } : props.request;
  const changes = moved ? undefined : props.changes;
  const cancelled = event.status === "cancelled";
  const last = lastDay(event.starts_at, event.ends_at);
  const gathers = !cancelled && event.gathers_at !== event.starts_at;
  return (
    <Row
      struck={cancelled}
      colour={colour}
      clash={clash}
      request={request}
      focusTarget={changes !== undefined}
      onOpen={onOpen && (() => onOpen(moved ?? event))}
      lead={
        event.all_day ? (
          calendarTexts.allDay
        ) : (
          <>
            {clock(event.starts_at)}
            {/* The end of a later day is told with its day, beside */}
            {last === day(event.starts_at) && (
              <LeadNote>
                <span className="sr-only">{calendarTexts.to} </span>
                {clock(event.ends_at)}
              </LeadNote>
            )}
          </>
        )
      }
      title={gameTitle(event)}
      marks={
        <>
          {cancelled && <Badge tone="danger">{calendarTexts.cancelled}</Badge>}
          {event.team && <Badge>{event.team}</Badge>}
          <Badge>{kindName(event.kind)}</Badge>
          {changes && event.maybe_game && <Badge tone="accent">{calendarTexts.maybeGame}</Badge>}
          {event.origin === "manual" && <Badge>{calendarTexts.addedInSkali}</Badge>}
        </>
      }
    >
      {last !== day(event.starts_at) && (
        <p>
          {event.all_day
            ? calendarTexts.until(dayName(last))
            : calendarTexts.untilAt(dayName(last), clock(event.ends_at))}
        </p>
      )}
      {gathers && (
        <p className="font-semibold text-text">{calendarTexts.gatherAt(clock(event.gathers_at))}</p>
      )}
      {event.venue && <p>{event.venue}</p>}
      {event.series && <p>{event.series}</p>}
      {note && <p className="font-semibold text-text">{note}</p>}
      {moved && (
        <p className="font-semibold text-text">
          {calendarTexts.newTimeFrom(dayName(day(moved.starts_at)), clock(moved.starts_at))}
        </p>
      )}
      {changes && event.origin === "manual" && (
        <div className="relative flex w-fit gap-2 pt-1.5">
          <Button variant="secondary" size="sm" onClick={() => changes.onEdit(event)}>
            {calendarTexts.edit}
            <span className="sr-only"> {event.title}</span>
          </Button>
          <Button
            variant="quiet"
            size="sm"
            data-delete={event.id}
            aria-disabled={changes.removing?.has(event.id)}
            onClick={() => changes.onDelete(event)}
          >
            {calendarTexts.delete}
            <span className="sr-only"> {event.title}</span>
          </Button>
        </div>
      )}
    </Row>
  );
}
