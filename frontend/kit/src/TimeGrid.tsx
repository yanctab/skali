import { Fragment, type CSSProperties, type ReactNode } from "react";
import {
  allGames,
  clockOf,
  dayOf,
  dotsOf,
  inOneLine,
  inWords,
  lastDay,
  longDay,
  marksOf,
  openName,
  partsByName,
  tones,
  type GridEvent,
} from "./calendar";
import { ClashMark } from "./ClashMark";
import { ColourDot } from "./ColourDot";
import { DayList } from "./DayList";
import { Dot } from "./Dot";
import { capitalised } from "./format";
import { Panel } from "./Panel";
import { RequestMark, RequestOutline } from "./RequestMark";
import { kitTexts } from "./texts";

interface TimeGridProps {
  /** One day, or the seven of a week, the earliest first. */
  days: string[];
  /** The earliest first. Those on none of the days are left out. */
  events: GridEvent[];
  /** The day that is marked as today. */
  today?: string;
  /**
   * What is shown in place of a week where there is no room for seven columns,
   * such as a list whose rows have buttons. Without one, the grid's own list by
   * day; `null` for nothing, such as while the events are read.
   */
  fallback?: ReactNode;
  /**
   * An empty hour of a day was tapped, such as to add something then; `time`
   * is such as `16:00`. The hours are buttons only with this, and are left out
   * of the tab order: offer the same by another button too.
   */
  onPickTime?: (day: string, time: string) => void;
  /**
   * With this, three events or more of a week's day at the same time are one
   * button that counts them. Tapping it calls this, to show their day.
   */
  onPickDay?: (day: string) => void;
}

/** The height of an hour with room to spare, in rem. */
const HOUR = 3;
/** The grid's rows of an hour, a quarter each: an event starts and ends on one. */
const QUARTERS = 4;
/** The shortest an event is drawn, in minutes, so that its time can be read. */
const SHORTEST = 40;
/** The shortest a marked event is drawn: room for its marks and its words. */
const MARKED = 90;
/** The hours that are always shown; events outside them widen the grid. */
const DAYTIME = { first: 8, last: 20 };
/** How many events of a week's day at the same time are each written out. */
const AT_ONCE = 2;

/** Whether an event is in the row at the top rather than at an hour. */
const atTop = ({ allDay, startsAt, endsAt }: GridEvent) =>
  allDay || lastDay(startsAt, endsAt) !== dayOf(startsAt);

const minutes = (time: string) => Number(time.slice(11, 13)) * 60 + Number(time.slice(14, 16));
const quarter = 60 / QUARTERS;

interface Placed {
  event: GridEvent;
  from: number;
  to: number;
  /** Which of the columns beside each other it is in, and how many there are. */
  lane: number;
  lanes: number;
}

/**
 * The events of one day with the room they take, in groups that overlap, one
 * through another: those of a group share the width in equal columns.
 */
function place(events: GridEvent[]): Placed[][] {
  const timed = events
    .map((event) => {
      const from = Math.floor(minutes(event.startsAt) / quarter) * quarter;
      // One that is not at the top and ends on a later day ends at midnight
      const end = dayOf(event.endsAt) === dayOf(event.startsAt) ? minutes(event.endsAt) : 24 * 60;
      const shortest = event.clash || event.request ? MARKED : SHORTEST;
      const to = Math.ceil(Math.max(end, from + shortest) / quarter) * quarter;
      return { event, from, to, lane: 0, lanes: 1 };
    })
    .sort((a, b) => a.from - b.from || b.to - a.to);
  const clusters: Placed[][] = [];
  let cluster: Placed[] = [];
  let ends: number[] = [];
  const close = () => {
    for (const placed of cluster) placed.lanes = ends.length;
  };
  for (const placed of timed) {
    if (ends.every((end) => end <= placed.from)) {
      close();
      cluster = [];
      clusters.push(cluster);
      ends = [];
    }
    const free = ends.findIndex((end) => end <= placed.from);
    placed.lane = free < 0 ? ends.length : free;
    ends[placed.lane] = placed.to;
    cluster.push(placed);
  }
  close();
  return clusters;
}

/**
 * The events of a day or a week against the hours, which run down the side. An
 * hour is as high as what is written in it asks for, so that no event is cut.
 * Events that overlap sit side by side in a wide day, and else one under the
 * other; all-day events and those over more than one day sit in a row at the
 * top. Where a week has no room for seven columns it is a list by day. It is a
 * panel of its own. For light surfaces.
 */
export function TimeGrid({ days, events, today, fallback, onPickTime, onPickDay }: TimeGridProps) {
  const last = days[days.length - 1]!;
  const long = events.filter(
    (event) =>
      atTop(event) &&
      dayOf(event.startsAt) <= last &&
      lastDay(event.startsAt, event.endsAt) >= days[0]!,
  );
  const columns = days.map((day) =>
    place(events.filter((event) => !atTop(event) && dayOf(event.startsAt) === day)),
  );
  const shown = columns.flat(2);
  const first = Math.min(DAYTIME.first, ...shown.map(({ from }) => Math.floor(from / 60)));
  const end = Math.max(
    DAYTIME.last,
    ...shown.map(({ to }) => Math.ceil(Math.min(to, 24 * 60) / 60)),
  );
  const hours = Array.from({ length: end - first }, (_, index) => first + index);
  /** The rows from one time of day to another; what ends later stops at the foot. */
  const rows = (from: number, to: number) =>
    `${(from - first * 60) / quarter + 1} / ${(Math.min(to, end * 60) - first * 60) / quarter + 1}`;
  // The hours' column, and one as wide for each day
  const template = { gridTemplateColumns: `3.25rem repeat(${days.length}, minmax(0, 1fr))` };
  const week = days.length > 1;

  const grid = (
    <Panel>
      <div className="flex flex-col">
        <div className="grid border-b border-border pb-2" style={template}>
          {days.map((day, index) => (
            <p
              key={day}
              className={`flex flex-col items-center text-sm ${day === today ? "text-primary-ink" : "text-muted"}`}
              style={{ gridColumn: index + 2 }}
            >
              {capitalised(inWords(day, { weekday: "short" }))}
              <span
                className={`flex size-9 items-center justify-center rounded-full font-display text-row-lead font-extrabold tabular-nums ${day === today ? "bg-primary text-on-primary" : "text-text"}`}
              >
                {Number(day.slice(8))}
                {day === today && <span className="sr-only"> {kitTexts.today}</span>}
              </span>
            </p>
          ))}
        </div>
        {long.length > 0 && (
          <div
            className="grid grid-flow-row-dense gap-y-1 border-b border-border py-2"
            style={template}
          >
            <p className="col-start-1 row-start-1 text-badge text-muted">{kitTexts.allDay}</p>
            {long.map((event) => {
              const from = days.findIndex((day) => day >= dayOf(event.startsAt));
              const to = days.filter((day) => day <= lastDay(event.startsAt, event.endsAt)).length;
              return (
                <Block
                  key={event.id}
                  event={event}
                  style={{ gridColumn: `${from + 2} / ${to + 2}` }}
                  time={event.allDay ? "" : clockOf(event.startsAt)}
                />
              );
            })}
          </div>
        )}
        <div
          className="grid pt-3"
          style={{
            ...template,
            gridTemplateRows: `repeat(${hours.length * QUARTERS}, minmax(${HOUR / QUARTERS}rem, auto))`,
          }}
        >
          {hours.map((hour) => (
            <p
              key={hour}
              aria-hidden
              className="-translate-y-2 text-badge text-muted tabular-nums"
              style={{ gridColumn: 1, gridRow: rows(hour * 60, (hour + 1) * 60) }}
            >
              {String(hour).padStart(2, "0")}:00
            </p>
          ))}
          {columns.map((column, index) => {
            const day = days[index]!;
            const gridColumn = index + 2;
            return (
              <Fragment key={day}>
                {hours.map((hour) => {
                  const line = "border-t border-l border-t-border/60 border-l-border";
                  const style = { gridColumn, gridRow: rows(hour * 60, (hour + 1) * 60) };
                  if (!onPickTime) return <div key={hour} className={line} style={style} />;
                  const time = `${String(hour).padStart(2, "0")}:00`;
                  return (
                    <button
                      key={hour}
                      type="button"
                      tabIndex={-1}
                      aria-label={kitTexts.addAt(time, longDay(day))}
                      onClick={() => onPickTime(day, time)}
                      className={`cursor-pointer ${line} hover:bg-primary-tint`}
                      style={style}
                    />
                  );
                })}
                {column.map((cluster) => {
                  const from = cluster[0]!.from;
                  const style = {
                    gridColumn,
                    gridRow: rows(from, Math.max(...cluster.map(({ to }) => to))),
                  };
                  const key = cluster[0]!.event.id;
                  if (week && cluster[0]!.lanes > AT_ONCE && onPickDay) {
                    return (
                      <Crowd
                        key={key}
                        day={day}
                        events={cluster.map(({ event }) => event)}
                        style={style}
                        onPick={() => onPickDay(day)}
                      />
                    );
                  }
                  // One under the other, each in the column's full width. A day
                  // that is wide enough sets them side by side, on its own rows
                  const beside = !week && cluster[0]!.lanes > 1;
                  return (
                    <div
                      key={key}
                      className={`relative flex min-w-0 flex-col gap-0.5 ${beside ? "@2xl:grid @2xl:grid-rows-subgrid @2xl:gap-0" : ""}`}
                      style={{
                        ...style,
                        ...(beside && {
                          gridTemplateColumns: `repeat(${cluster[0]!.lanes}, minmax(0, 1fr))`,
                        }),
                      }}
                    >
                      {cluster.map((placed) => (
                        <Block
                          key={placed.event.id}
                          event={placed.event}
                          className="flex-auto"
                          style={
                            beside
                              ? {
                                  gridColumn: placed.lane + 1,
                                  // Counted from where its group starts
                                  gridRow: rows(
                                    placed.from - from + first * 60,
                                    Math.min(placed.to, end * 60) - from + first * 60,
                                  ),
                                }
                              : undefined
                          }
                          time={clockOf(placed.event.startsAt)}
                        />
                      ))}
                    </div>
                  );
                })}
              </Fragment>
            );
          })}
        </div>
      </div>
    </Panel>
  );

  // The width of the grid's own box says how events at the same time are set
  if (!week) return <div className="@container">{grid}</div>;
  return (
    <div className="@container">
      <div className="hidden @2xl:block">{grid}</div>
      <div className="@2xl:hidden">
        {fallback === undefined ? <DayList days={days} events={events} /> : fallback}
      </div>
    </div>
  );
}

/** What an outlined event has in place of its tone's fill and edge. */
const outlined = { fill: "bg-surface", edge: "border-transparent" };

interface BlockProps {
  event: GridEvent;
  /** When it starts, on a line above the title; empty for none. */
  time: string;
  style?: CSSProperties;
  className?: string;
}

interface CrowdProps {
  day: string;
  /** The earliest first. */
  events: GridEvent[];
  style: CSSProperties;
  onPick: () => void;
}

/** Events too many to read side by side: how many, and a dot for each kind. */
function Crowd({ day, events, style, onPick }: CrowdProps) {
  const time = clockOf(events[0]!.startsAt);
  const marks = marksOf(events);
  const games = allGames(events);
  const showDay = games ? kitTexts.showGameDay : kitTexts.showDay;
  return (
    <div className="relative flex min-w-0 flex-col px-px" style={style}>
      <button
        type="button"
        aria-label={[showDay(events.length, time, longDay(day)), ...marks.words].join(", ")}
        title={events.map((event) => inOneLine(clockOf(event.startsAt), event)).join("\n")}
        onClick={onPick}
        className="flex w-full flex-auto cursor-pointer flex-col rounded-field border border-muted bg-surface px-1.5 text-left text-badge leading-tight text-text hover:bg-primary-tint"
      >
        <span>
          <span className="mr-1 font-semibold tabular-nums">{time}</span>
          {(games ? kitTexts.gameCount : kitTexts.eventCount)(events.length)}
        </span>
        <span aria-hidden className="flex flex-wrap items-center gap-1">
          {dotsOf(events).map(([key, look]) => (
            <Dot key={key} {...look} />
          ))}
          {marks.clashes.map((kind) => (
            <ClashMark key={kind} kind={kind} />
          ))}
          {marks.requests.map((request) => (
            <RequestMark key={`${request.state} ${request.movesTo}`} {...request} />
          ))}
        </span>
      </button>
    </div>
  );
}

/**
 * One event: its tone's fill with an edge, and as much of it written as fits.
 * One that can be opened is a button.
 */
function Block({ event, time, style, className = "" }: BlockProps) {
  const { fill, edge } = event.outline ? outlined : tones[event.tone];
  // In a grid under 56rem a long word breaks at a syllable, with a hyphen, in
  // its language; in a wider one, and one with none known, only where it would
  // overflow
  const box = `relative w-full flex-auto rounded-field border-l-3 px-1.5 py-0.5 text-sm wrap-break-word hyphens-auto @4xl:hyphens-manual ${fill} ${edge} ${event.struck ? "text-muted line-through" : "text-text"}`;
  const named = (text: string) =>
    partsByName(text, event.names?.words ?? []).map((part, index) =>
      part.name ? (
        <span key={index} lang={event.names!.lang}>
          {part.text}
        </span>
      ) : (
        part.text
      ),
    );
  const words = (
    <>
      {/* The marks first: they are what is looked for */}
      {(event.clash || event.request) && (
        <span className="block">
          <span className="inline-flex max-w-full flex-wrap gap-1 pb-0.5">
            {event.clash && <ClashMark kind={event.clash} />}
            {event.request && <RequestMark {...event.request} />}
          </span>
        </span>
      )}
      {(time || event.writeKind) && (
        <span className="block">
          {time && <span className="font-semibold tabular-nums">{time}</span>}
          {time && event.writeKind && " "}
          {event.writeKind && <span className="text-badge text-muted">{event.kind}</span>}
        </span>
      )}
      {/* The dot has a box beside the title's, so that no line parts them */}
      {event.colour ? (
        <span className="flex gap-1">
          <span className="flex h-lh shrink-0 items-center">
            <ColourDot colour={event.colour} />
          </span>
          <span className="min-w-0">{named(event.title)}</span>
        </span>
      ) : (
        named(event.title)
      )}
      {event.detail && <span className="block text-muted">{named(event.detail)}</span>}
      <span className="sr-only">
        {!event.writeKind && `, ${event.kind}`}
        {event.struck && `, ${kitTexts.cancelled}`}
      </span>
      {event.request && <RequestOutline state={event.request.state} />}
    </>
  );
  return (
    <div
      className={`flex min-w-0 flex-col px-px ${className}`}
      style={style}
      title={inOneLine(time, event)}
    >
      {event.onOpen ? (
        // A button centres what is in it: the column keeps the words at the top
        <button
          type="button"
          aria-label={openName(time, event, dayOf(event.startsAt))}
          onClick={event.onOpen}
          className={`flex cursor-pointer flex-col text-left hover:brightness-95 ${box}`}
        >
          <span>{words}</span>
        </button>
      ) : (
        <div className={box}>{words}</div>
      )}
    </div>
  );
}
