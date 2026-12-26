import { Button, MonthGrid, Tabs, TimeGrid, addDays, type GridEvent } from "@skali/kit";
import { EventList } from "./EventList";
import { kindNames, today, type CalendarEvent } from "./schedule";
import { period, step, viewNames, views, type PeriodView, type View } from "./view";

/** What the list view can read more of, at its two ends. */
interface Paging {
  earlier: boolean;
  more: boolean;
  onEarlier: () => void;
  onMore: () => void;
}

interface CalendarViewsProps {
  view: View;
  onView: (view: View) => void;
  /** The day whose day, week or month is shown. */
  date: string;
  onDate: (date: string) => void;
  /** What the view shows, the earliest first; null until it is read. */
  events: CalendarEvent[] | null;
  /** What they are called; events without it. */
  noun?: string;
  paging?: Paging;
}

// One colour to each kind, in the grids
const tones: Record<CalendarEvent["kind"], GridEvent["tone"]> = {
  match: "primary",
  cup: "secondary",
  practice: "neutral",
  event: "accent",
};

function gridEvent(event: CalendarEvent, withVenue: boolean): GridEvent {
  return {
    id: event.id,
    title: event.home && event.away ? `${event.home} – ${event.away}` : event.title,
    detail: [event.team, withVenue && event.venue].filter(Boolean).join(", "),
    startsAt: event.starts_at,
    endsAt: event.ends_at,
    allDay: event.all_day,
    kind: kindNames[event.kind],
    tone: tones[event.kind],
    struck: event.status === "cancelled",
  };
}

/** The same events as a list, a day, a week or a month, picked in a row above. */
export function CalendarViews(props: CalendarViewsProps) {
  const { view, onView } = props;
  return (
    <Tabs
      label="View"
      selected={view}
      onSelect={(id) => onView(id as View)}
      tabs={views.map((id) => ({
        id,
        label: viewNames[id],
        content: id !== view ? null : <Body {...props} />,
      }))}
    />
  );
}

function Body({ view, onView, date, onDate, events, noun = "events", paging }: CalendarViewsProps) {
  // Without paging there is nothing to read more of, such as in a week
  const list = (listed: CalendarEvent[], pages?: Paging) => (
    <EventList
      events={listed}
      noun={noun}
      {...(pages ?? { earlier: false, more: false, onEarlier() {}, onMore() {} })}
    />
  );
  if (view === "list") return events && list(events, paging);
  return (
    <div className="flex flex-col gap-4">
      <PeriodBar view={view} date={date} onDate={onDate} />
      {view === "month" ? (
        <MonthGrid
          month={date.slice(0, 7)}
          events={(events ?? []).map((event) => gridEvent(event, false))}
          today={today()}
          onPickDay={(day) => {
            onDate(day);
            onView("day");
          }}
        />
      ) : (
        <TimeGrid
          days={daysOf(view, date)}
          events={(events ?? []).map((event) => gridEvent(event, view === "day"))}
          today={today()}
          // Empty while the week is read, so that the columns don't flash by
          fallback={
            view !== "week" ? undefined : !events ? null : events.length > 0 ? (
              list(events)
            ) : (
              <p>There are no {noun} this week.</p>
            )
          }
        />
      )}
    </div>
  );
}

function daysOf(view: "day" | "week", date: string): string[] {
  const { from } = period(view, date);
  return view === "day" ? [from] : [0, 1, 2, 3, 4, 5, 6].map((index) => addDays(from, index));
}

interface PeriodBarProps {
  view: PeriodView;
  date: string;
  onDate: (date: string) => void;
}

/** Which period is shown, and the way to the ones around it. */
function PeriodBar({ view, date, onDate }: PeriodBarProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-2">
      <p aria-live="polite" className="font-semibold">
        {period(view, date).title}
      </p>
      <div className="flex gap-1">
        <Button variant="quiet" size="sm" onClick={() => onDate(step(view, date, -1))}>
          Previous
        </Button>
        <Button variant="quiet" size="sm" onClick={() => onDate(today())}>
          Today
        </Button>
        <Button variant="quiet" size="sm" onClick={() => onDate(step(view, date, 1))}>
          Next
        </Button>
      </div>
    </div>
  );
}
