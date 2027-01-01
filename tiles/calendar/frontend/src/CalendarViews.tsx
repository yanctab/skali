import {
  Button,
  Hint,
  MonthGrid,
  SectionTitle,
  Tabs,
  TimeGrid,
  addDays,
  type EventRequest,
  type GridEvent,
} from "@skali/kit";
import { useRef, type Ref, type RefObject } from "react";
import type { Changes } from "./eventFields";
import { EventList } from "./EventList";
import type { Noun } from "./query";
import {
  gameTitle,
  kindName,
  today,
  type CalendarEvent,
  type ClashMarks,
  type GameNotes,
  type TeamColours,
} from "./schedule";
import { calendarTexts } from "./texts";
import { period, step, viewName, views, type PeriodView, type View } from "./view";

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
  /** The calendar's timezone, which says what day today is. */
  timezone?: string;
  /** What the view shows, the earliest first; null until it is read. */
  events: CalendarEvent[] | null;
  colours?: TeamColours;
  /** The mark of each game that clashes. */
  marks?: ClashMarks;
  /** What else is said of a game. */
  notes?: GameNotes;
  /** Where the request of each game stands. */
  requests?: Record<number, EventRequest>;
  /** What a week that is a list says when it has nothing. */
  emptyWeek?: string;
  /** What they are called; events without it. */
  noun?: Noun;
  paging?: Paging;
  /** Given to those who may add, edit and delete events. */
  changes?: Changes;
  /** An event was clicked, tapped or picked by keyboard. */
  onOpen?: (event: CalendarEvent) => void;
}

function gridEvent(
  event: CalendarEvent,
  withVenue: boolean,
  onOpen?: (event: CalendarEvent) => void,
  colours?: TeamColours,
  marks?: ClashMarks,
  notes?: GameNotes,
  /** The reader may answer the tag "may be a game". */
  marking = false,
  requests?: Record<number, EventRequest>,
): GridEvent {
  const { moved } = event;
  return {
    onOpen: onOpen && (() => onOpen(moved ?? event)),
    outline: moved !== undefined,
    request: moved ? { state: "accepted" } : requests?.[event.id],
    id: event.id,
    title: gameTitle(event),
    game: !moved && (event.kind === "match" || event.kind === "cup") && !event.maybe_game,
    // The clubs and the teams are Swedish, whatever language the page is in
    names: {
      lang: "sv",
      words: [event.team, event.home, event.away].filter((name): name is string => !!name),
    },
    detail: [
      moved && calendarTexts.newTime,
      marking && event.maybe_game && calendarTexts.maybeGame,
      event.team,
      withVenue && event.venue,
      notes?.[event.id],
    ]
      .filter(Boolean)
      .join(", "),
    startsAt: event.starts_at,
    endsAt: event.ends_at,
    allDay: event.all_day,
    kind: kindName(event.kind),
    // Grey: the colour there is says whose it is, and the kind is written
    tone: "neutral",
    writeKind: true,
    colour: colours?.[event.team],
    clash: marks?.[event.id],
    struck: event.status === "cancelled",
  };
}

/** The same events as a list, a day, a week or a month, picked in a row above. */
export function CalendarViews(props: CalendarViewsProps) {
  const { view, onView } = props;
  // A day was picked in a grid, and what had the focus went away with it
  const picked = useRef(false);
  return (
    <Tabs
      label={calendarTexts.viewLabel}
      selected={view}
      onSelect={(id) => onView(id as View)}
      tabs={views.map((id) => ({
        id,
        label: viewName(id),
        content: id !== view ? null : <Body {...props} picked={picked} />,
      }))}
    />
  );
}

/**
 * A ref for the title of a picked day: it takes the focus once, so that the Tab
 * key goes on from there. The title and not an event of the day: it is there
 * before the events are read, and most events of a grid take no focus.
 */
export function focusPicked(picked: RefObject<boolean>) {
  return (title: HTMLElement | null) => {
    if (!title || !picked.current) return;
    picked.current = false;
    title.focus();
  };
}

function Body(props: CalendarViewsProps & { picked: RefObject<boolean> }) {
  const { view, onView, date, onDate, events, noun = "events", paging, changes, picked } = props;
  const { onOpen, colours, marks, notes, requests } = props;
  const now = today(props.timezone);
  // Without paging there is nothing to read more of, such as in a week
  const list = (listed: CalendarEvent[], pages?: Paging) => (
    <EventList
      events={listed}
      colours={colours}
      marks={marks}
      notes={notes}
      requests={requests}
      noun={noun}
      changes={changes}
      onOpen={onOpen}
      {...(pages ?? { earlier: false, more: false, onEarlier() {}, onMore() {} })}
    />
  );
  if (view === "list") return events && list(events, paging);
  const showDay = (day: string) => {
    picked.current = true;
    onDate(day);
    onView("day");
  };
  return (
    <div className="flex flex-col gap-4">
      <PeriodBar
        view={view}
        date={date}
        onDate={onDate}
        today={now}
        titleRef={view === "day" ? focusPicked(picked) : undefined}
      />
      {view === "month" ? (
        <MonthGrid
          month={date.slice(0, 7)}
          events={(events ?? []).map((event) =>
            gridEvent(event, false, onOpen, colours, marks, undefined, false, requests),
          )}
          today={now}
          onPickDay={showDay}
        />
      ) : (
        <TimeGrid
          days={daysOf(view, date)}
          events={(events ?? []).map((event) =>
            gridEvent(event, view === "day", onOpen, colours, marks, notes, !!changes, requests),
          )}
          today={now}
          onPickTime={changes?.onAdd}
          onPickDay={showDay}
          // Empty while the week is read, so that the columns don't flash by
          fallback={
            view !== "week" ? undefined : !events ? null : events.length > 0 ? (
              list(events)
            ) : (
              <p>
                {props.emptyWeek ??
                  (noun === "games"
                    ? calendarTexts.noGamesThisWeek
                    : calendarTexts.noEventsThisWeek)}
              </p>
            )
          }
        />
      )}
      {changes && (
        <OwnEvents
          view={view}
          events={events ?? []}
          colours={colours}
          marks={marks}
          notes={notes}
          requests={requests}
          changes={changes}
          onOpen={onOpen}
        />
      )}
    </div>
  );
}

interface OwnEventsProps {
  view: PeriodView;
  /** All of the period's. */
  events: CalendarEvent[];
  colours?: TeamColours;
  marks?: ClashMarks;
  notes?: GameNotes;
  requests?: Record<number, EventRequest>;
  changes: Changes;
  onOpen?: (event: CalendarEvent) => void;
}

/**
 * Under a grid, what can be changed of its period: the events added in skali,
 * each with its buttons. A narrow week is a list, whose rows have them.
 */
function OwnEvents(props: OwnEventsProps) {
  const { view, events, colours, marks, notes, requests, changes, onOpen } = props;
  const own = events.filter((event) => event.origin === "manual" && !event.moved);
  const content = (
    <div className="flex flex-col gap-3">
      {view !== "month" && <Hint>{calendarTexts.tapHour}</Hint>}
      {own.length > 0 && (
        <section className="flex flex-col gap-3">
          <SectionTitle as="h2">{calendarTexts.addedInSkali}</SectionTitle>
          <EventList
            events={own}
            colours={colours}
            marks={marks}
            notes={notes}
            requests={requests}
            headings="h3"
            changes={changes}
            onOpen={onOpen}
            earlier={false}
            more={false}
            onEarlier={() => {}}
            onMore={() => {}}
          />
        </section>
      )}
    </div>
  );
  if (view !== "week") return content;
  return (
    <div className="@container">
      <div className="hidden @2xl:block">{content}</div>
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
  today: string;
  titleRef?: Ref<HTMLParagraphElement>;
}

/** Which period is shown, and the way to the ones around it. */
function PeriodBar({ view, date, onDate, today, titleRef }: PeriodBarProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-2">
      <p ref={titleRef} tabIndex={-1} aria-live="polite" className="font-semibold">
        {period(view, date).title}
      </p>
      <div className="flex gap-1">
        <Button variant="quiet" size="sm" onClick={() => onDate(step(view, date, -1))}>
          {calendarTexts.previous}
        </Button>
        <Button variant="quiet" size="sm" onClick={() => onDate(today)}>
          {calendarTexts.today}
        </Button>
        <Button variant="quiet" size="sm" onClick={() => onDate(step(view, date, 1))}>
          {calendarTexts.next}
        </Button>
      </div>
    </div>
  );
}
