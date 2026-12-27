import { Badge, Button, LeadNote, Panel, Row, RowList, SectionTitle, lastDay } from "@skali/kit";
import type { Changes } from "./eventFields";
import { byDay, clock, day, dayName, kindNames, kindTones, type CalendarEvent } from "./schedule";

interface EventListProps {
  /** The earliest first. */
  events: CalendarEvent[];
  /** What they are called; events without it. */
  noun?: string;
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
    <div className="flex flex-col gap-6">
      {earlier && (
        <div>
          <Button variant="quiet" size="sm" onClick={onEarlier}>
            Earlier
          </Button>
        </div>
      )}
      {byDay(events).map(([date, onThatDay]) => (
        <section key={date} className="flex flex-col gap-2">
          <SectionTitle as={headings}>{dayName(date)}</SectionTitle>
          <Panel>
            <RowList>
              {onThatDay.map((event) => (
                <EventRow key={event.id} event={event} changes={changes} onOpen={onOpen} />
              ))}
            </RowList>
          </Panel>
        </section>
      ))}
      {more && (
        <div>
          <Button variant="secondary" onClick={onMore}>
            Show later {noun}
          </Button>
        </div>
      )}
    </div>
  );
}

type EventRowProps = Pick<EventListProps, "changes" | "onOpen"> & { event: CalendarEvent };

function EventRow({ event, changes, onOpen }: EventRowProps) {
  const cancelled = event.status === "cancelled";
  const last = lastDay(event.starts_at, event.ends_at);
  const gathers = !cancelled && event.gathers_at !== event.starts_at;
  return (
    <Row
      struck={cancelled}
      onOpen={onOpen && (() => onOpen(event))}
      lead={
        event.all_day ? (
          "All day"
        ) : (
          <>
            {clock(event.starts_at)}
            {/* The end of a later day is told with its day, beside */}
            {last === day(event.starts_at) && (
              <LeadNote>
                <span className="sr-only">to </span>
                {clock(event.ends_at)}
              </LeadNote>
            )}
          </>
        )
      }
      title={event.home && event.away ? `${event.home} – ${event.away}` : event.title}
      marks={
        <>
          {cancelled && <Badge tone="danger">Cancelled</Badge>}
          {event.team && <Badge>{event.team}</Badge>}
          <Badge tone={kindTones[event.kind]}>{kindNames[event.kind]}</Badge>
          {event.origin === "manual" && <Badge>Added in skali</Badge>}
        </>
      }
    >
      {last !== day(event.starts_at) && (
        <p>
          Until {dayName(last)}
          {!event.all_day && ` at ${clock(event.ends_at)}`}
        </p>
      )}
      {gathers && <p className="font-semibold text-text">Gather at {clock(event.gathers_at)}</p>}
      {event.venue && <p>{event.venue}</p>}
      {event.series && <p>{event.series}</p>}
      {changes && event.origin === "manual" && (
        <div className="relative flex w-fit gap-2 pt-1.5">
          <Button variant="secondary" size="sm" onClick={() => changes.onEdit(event)}>
            Edit<span className="sr-only"> {event.title}</span>
          </Button>
          <Button variant="quiet" size="sm" onClick={() => changes.onDelete(event)}>
            Delete<span className="sr-only"> {event.title}</span>
          </Button>
        </div>
      )}
    </Row>
  );
}
