import type { CSSProperties, ReactNode } from "react";
import {
  clockOf,
  dayOf,
  dotsOf,
  inOneLine,
  inWords,
  lastDay,
  longDay,
  marksOf,
  openName,
  tones,
  type GridEvent,
} from "./calendar";
import { ClashMark } from "./ClashMark";
import { ColourDot } from "./ColourDot";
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
  /** What is shown in place of a week where there is no room for seven columns. */
  fallback?: ReactNode;
  /**
   * An empty hour of a day was tapped, such as to add something then; `time`
   * is such as `16:00`. The hours are buttons only with this, and are left out
   * of the tab order: offer the same by another button too.
   */
  onPickTime?: (day: string, time: string) => void;
  /**
   * With this, events of a week that would be too narrow side by side are one
   * button that counts them: more than two always, two where a day's column is
   * under 9rem. Tapping it calls this, to show their day.
   */
  onPickDay?: (day: string) => void;
}

/** The height of an hour, in rem. */
const HOUR = 3;
/** The shortest an event is drawn, in minutes, so that its time can be read. */
const SHORTEST = 40;
/** The shortest a marked event is drawn: room for its marks and its words. */
const MARKED = 90;
/** The hours that are always shown; events outside them widen the grid. */
const DAYTIME = { first: 8, last: 20 };
/** How many events of a week's day are read side by side, in a wide column. */
const SIDE_BY_SIDE = 2;
// Which of the two is drawn follows the width of the day's column, 9rem: half
// of it holds a time and a short word
const WHERE_WIDE = "@max-[9rem]:hidden";
const WHERE_NARROW = "@min-[9rem]:hidden";

/** Whether an event is in the row at the top rather than at an hour. */
const atTop = ({ allDay, startsAt, endsAt }: GridEvent) =>
  allDay || lastDay(startsAt, endsAt) !== dayOf(startsAt);

const minutes = (time: string) => Number(time.slice(11, 13)) * 60 + Number(time.slice(14, 16));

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
      const from = minutes(event.startsAt);
      // One that is not at the top and ends on a later day ends at midnight
      const end = dayOf(event.endsAt) === dayOf(event.startsAt) ? minutes(event.endsAt) : 24 * 60;
      const shortest = event.clash || event.request ? MARKED : SHORTEST;
      return { event, from, to: Math.max(end, from + shortest), lane: 0, lanes: 1 };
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
 * The events of a day or a week against the hours, which run down the side.
 * Events that overlap sit side by side, or are one button where a week has too
 * little room for that; all-day events and those over more than one day sit in
 * a row at the top. It is a panel of its own. For light surfaces.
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
  const share = (minutes: number) => `${(minutes / ((end - first) * 60)) * 100}%`;
  // The hours' column, and one as wide for each day
  const template = { gridTemplateColumns: `3.25rem repeat(${days.length}, minmax(0, 1fr))` };
  const narrow = days.length > 1 && fallback !== undefined;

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
        <div className="grid pt-3" style={template}>
          <div aria-hidden className="flex flex-col">
            {hours.map((hour) => (
              <p
                key={hour}
                className="-translate-y-2 text-badge text-muted tabular-nums"
                style={{ height: `${HOUR}rem` }}
              >
                {String(hour).padStart(2, "0")}:00
              </p>
            ))}
          </div>
          {columns.map((column, index) => (
            <div key={days[index]} className="@container/hours relative border-l border-border">
              {hours.map((hour) => {
                const line = "border-t border-border/60";
                const height = { height: `${HOUR}rem` };
                if (!onPickTime) return <div key={hour} className={line} style={height} />;
                const day = days[index]!;
                const time = `${String(hour).padStart(2, "0")}:00`;
                return (
                  <button
                    key={hour}
                    type="button"
                    tabIndex={-1}
                    aria-label={kitTexts.addAt(time, longDay(day))}
                    onClick={() => onPickTime(day, time)}
                    className={`block w-full cursor-pointer ${line} hover:bg-primary-tint`}
                    style={height}
                  />
                );
              })}
              {column.map((cluster) => {
                const room = (from: number, to: number) => ({
                  top: share(from - first * 60),
                  height: share(Math.min(to, end * 60) - from),
                });
                const lanes = cluster[0]!.lanes;
                const shares = days.length > 1 && lanes > 1;
                // Whether the group can give way to a button
                const crowds = shares && onPickDay !== undefined;
                const day = days[index]!;
                const button = crowds && (
                  <Crowd
                    key="crowd"
                    day={day}
                    events={cluster.map(({ event }) => event)}
                    style={room(cluster[0]!.from, Math.max(...cluster.map(({ to }) => to)))}
                    className={lanes > SIDE_BY_SIDE ? "" : WHERE_NARROW}
                    onPick={() => onPickDay(day)}
                  />
                );
                if (crowds && lanes > SIDE_BY_SIDE) return button;
                const blocks = cluster.map(({ event, from, to, lane }) => (
                  <Block
                    key={event.id}
                    event={event}
                    className={`absolute ${crowds ? WHERE_WIDE : ""}`}
                    style={{
                      ...room(from, to),
                      left: `${(lane / lanes) * 100}%`,
                      width: `${100 / lanes}%`,
                    }}
                    time={clockOf(event.startsAt)}
                    narrow={shares}
                  />
                ));
                return [...blocks, button];
              })}
            </div>
          ))}
        </div>
      </div>
    </Panel>
  );

  if (!narrow) return grid;
  return (
    <div className="@container">
      <div className="hidden @2xl:block">{grid}</div>
      <div className="@2xl:hidden">{fallback}</div>
    </div>
  );
}

interface BlockProps {
  event: GridEvent;
  /** When it starts, written before the title; empty for none. */
  time: string;
  style: CSSProperties;
  className?: string;
  /** It shares a week's column: the time takes a line, for the words to have it all. */
  narrow?: boolean;
}

interface CrowdProps {
  day: string;
  /** The earliest first. */
  events: GridEvent[];
  style: CSSProperties;
  className: string;
  onPick: () => void;
}

/** Events too many to read side by side: how many, and a dot for each kind. */
function Crowd({ day, events, style, className, onPick }: CrowdProps) {
  const time = clockOf(events[0]!.startsAt);
  const marks = marksOf(events);
  return (
    <div className={`absolute inset-x-0 px-px ${className}`} style={style}>
      <button
        type="button"
        aria-label={[kitTexts.showDay(events.length, time, longDay(day)), ...marks.words].join(
          ", ",
        )}
        title={events.map((event) => inOneLine(clockOf(event.startsAt), event)).join("\n")}
        onClick={onPick}
        className="flex size-full cursor-pointer flex-col items-start overflow-hidden rounded-field border border-muted bg-surface px-1.5 text-left text-badge leading-tight text-text hover:bg-primary-tint"
      >
        <span>
          <span className="mr-1 font-semibold tabular-nums">{time}</span>
          {kitTexts.eventCount(events.length)}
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
 * One event: its kind's fill with an edge, and as much of it written as fits.
 * One that can be opened is a button.
 */
function Block({ event, time, style, className = "", narrow }: BlockProps) {
  const { fill, edge } = tones[event.tone];
  const box = `relative h-full w-full overflow-hidden rounded-field border-l-3 px-1.5 py-0.5 text-sm break-words ${fill} ${edge} ${event.struck ? "text-muted line-through" : "text-text"}`;
  const words = (
    <>
      {/* The marks first: a short event is cut off at its foot */}
      {(event.clash || event.request) && (
        <span className="block">
          <span className="inline-flex max-w-full flex-wrap gap-1 pb-0.5">
            {event.clash && <ClashMark kind={event.clash} />}
            {event.request && <RequestMark {...event.request} />}
          </span>
        </span>
      )}
      {time && (
        <span className={`mr-1 ${narrow ? "block " : ""}font-semibold tabular-nums`}>{time}</span>
      )}
      {/* The dot is held to the title by a space that does not break */}
      {event.colour && <ColourDot colour={event.colour} />}
      {event.colour ? "\u00a0" : " "}
      {event.title}
      {event.detail && <span className="block text-muted">{event.detail}</span>}
      <span className="sr-only">
        , {event.kind}
        {event.struck && `, ${kitTexts.cancelled}`}
      </span>
      {event.request && <RequestOutline state={event.request.state} />}
    </>
  );
  return (
    <div className={`min-w-0 px-px ${className}`} style={style} title={inOneLine(time, event)}>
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
