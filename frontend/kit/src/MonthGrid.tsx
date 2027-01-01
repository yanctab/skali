import { MessageSquare, TriangleAlert } from "lucide-react";
import {
  allGames,
  clockOf,
  dayOf,
  dotsOf,
  inWords,
  lastDay,
  longDay,
  marksOf,
  monthDays,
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

interface MonthGridProps {
  /** Such as `2027-08`. */
  month: string;
  /** The earliest first. */
  events: GridEvent[];
  /** The day that is marked as today. */
  today?: string;
  /** How many events of a day are written; the others are counted. */
  limit?: number;
  /** A day was tapped. */
  onPickDay: (day: string) => void;
}

/**
 * A month in whole weeks. A day shows its first events in the colours of their
 * kinds and how many more there are; where it is narrow, a dot for each kind.
 * The whole day is a button, and on it an event that can be opened is one of
 * its own. A key under the grid names the colours of the kinds, but not of the
 * events that have `writeKind`, whose colour is not their kind's. A month
 * writes no kind, so that its days stay low. It is a panel of its own. For
 * light surfaces.
 */
export function MonthGrid({ month, events, today, limit = 3, onPickDay }: MonthGridProps) {
  const days = monthDays(month);
  const on = (day: string) =>
    events.filter(
      (event) => dayOf(event.startsAt) <= day && lastDay(event.startsAt, event.endsAt) >= day,
    );
  // The kinds there are in the grid, each with its colour; not those whose
  // events have their kind written on them
  const kinds = new Map(
    days
      .flatMap(on)
      .filter(({ writeKind }) => !writeKind)
      .map(({ kind, tone }) => [kind, tone]),
  );

  return (
    <div className="@container">
      <Panel>
        <div className="grid grid-cols-7 gap-px">
          {days.slice(0, 7).map((day) => (
            <p key={day} aria-hidden className="pb-1 text-center text-sm text-muted">
              {capitalised(inWords(day, { weekday: "short" }))}
            </p>
          ))}
          {days.map((day) => {
            const onThatDay = on(day);
            const outside = day.slice(0, 7) !== month;
            const marks = marksOf(onThatDay);
            // The day's button lies under what is written on it, which lets
            // the pointer through to it but for the events that are buttons
            return (
              <div
                key={day}
                className={`relative flex min-w-0 flex-col ${outside ? "text-muted" : "text-text"}`}
              >
                <button
                  type="button"
                  aria-label={[
                    longDay(day),
                    day === today && kitTexts.today,
                    onThatDay.length > 0 &&
                      (allGames(onThatDay) ? kitTexts.gameCount : kitTexts.eventCount)(
                        onThatDay.length,
                      ),
                    ...marks.words,
                  ]
                    .filter(Boolean)
                    .join(", ")}
                  onClick={() => onPickDay(day)}
                  className="absolute inset-0 cursor-pointer rounded-field border-t border-border ease-(--motion-ease) hover:bg-primary-tint motion-safe:transition-colors motion-safe:duration-(--motion-duration)"
                />
                <div className="pointer-events-none relative flex min-h-16 flex-col items-stretch gap-1 p-1 @2xl:min-h-28">
                  <span
                    aria-hidden
                    className={`flex size-7 items-center justify-center self-center rounded-full font-semibold tabular-nums @2xl:self-start ${day === today ? "bg-primary text-on-primary" : ""}`}
                  >
                    {Number(day.slice(8))}
                  </span>
                  <span className="hidden @container/cell flex-col gap-0.5 @2xl:flex">
                    {onThatDay.slice(0, limit).map((event) => (
                      <Chip key={event.id} event={event} day={day} />
                    ))}
                    {onThatDay.length > limit && (
                      <span aria-hidden className="px-1 text-badge font-semibold">
                        {kitTexts.moreCount(onThatDay.length - limit)}
                      </span>
                    )}
                  </span>
                  <span aria-hidden className="flex flex-wrap justify-center gap-1 @2xl:hidden">
                    {dotsOf(onThatDay).map(([key, look]) => (
                      <Dot key={key} {...look} />
                    ))}
                    {/* No room for words: a sign for each kind of mark */}
                    {marks.words.length > 0 && (
                      <span className="flex basis-full justify-center gap-0.5">
                        {marks.clashes.length > 0 && (
                          <TriangleAlert size={14} className="text-danger" />
                        )}
                        {marks.requests.length > 0 && (
                          <MessageSquare size={14} className="text-primary-ink" />
                        )}
                      </span>
                    )}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
        {kinds.size > 0 && (
          <ul className="flex flex-wrap gap-x-4 gap-y-1 text-sm text-muted">
            {[...kinds].map(([kind, tone]) => (
              <li key={kind} className="flex items-center gap-1.5">
                <span aria-hidden className={`size-2.5 rounded-full ${tones[tone].dot}`} />
                {kind}
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </div>
  );
}

/** An event on a day, on one line; one that can be opened is a button. */
function Chip({ event, day }: { event: GridEvent; day: string }) {
  const time = !event.allDay && dayOf(event.startsAt) === day ? clockOf(event.startsAt) : "";
  const { fill, edge } = event.outline
    ? { fill: "bg-surface", edge: "border-transparent" }
    : tones[event.tone];
  const box = `relative rounded-field border-l-3 px-1 text-badge ${fill} ${edge} ${event.struck ? "text-muted line-through" : ""}`;
  const words = (
    <>
      <span className="block truncate">
        {time && <span className="mr-1 font-semibold tabular-nums">{time}</span>}
        {event.colour && <ColourDot colour={event.colour} />}
        {event.colour ? "\u00a0" : " "}
        {event.title}
      </span>
      {(event.clash || event.request) && (
        // Atomic, so that the line through a cancelled event leaves the marks
        <span className="inline-flex max-w-full flex-wrap gap-1 py-0.5">
          {event.clash && <ClashMark kind={event.clash} />}
          {event.request && <RequestMark {...event.request} />}
        </span>
      )}
      {event.request && <RequestOutline state={event.request.state} />}
    </>
  );
  if (!event.onOpen) {
    // The day's button says how many there are
    return (
      <span aria-hidden className={box}>
        {words}
      </span>
    );
  }
  return (
    <button
      type="button"
      aria-label={openName(time, event, day)}
      onClick={event.onOpen}
      className={`pointer-events-auto block w-full cursor-pointer text-left hover:brightness-95 ${box}`}
    >
      {words}
    </button>
  );
}
