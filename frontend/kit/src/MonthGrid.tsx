import { clockOf, dayOf, inWords, lastDay, monthDays, tones, type GridEvent } from "./calendar";
import { Panel } from "./Panel";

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
 * The whole day is a button. A key under the grid names the colours. It is a
 * panel of its own. For light surfaces.
 */
export function MonthGrid({ month, events, today, limit = 3, onPickDay }: MonthGridProps) {
  const days = monthDays(month);
  const on = (day: string) =>
    events.filter(
      (event) => dayOf(event.startsAt) <= day && lastDay(event.startsAt, event.endsAt) >= day,
    );
  // The kinds there are in the grid, each with its colour
  const kinds = new Map(days.flatMap(on).map(({ kind, tone }) => [kind, tone]));

  return (
    <div className="@container">
      <Panel>
        <div className="grid grid-cols-7 gap-px">
          {days.slice(0, 7).map((day) => (
            <p key={day} aria-hidden className="pb-1 text-center text-sm text-muted">
              {inWords(day, { weekday: "short" })}
            </p>
          ))}
          {days.map((day) => {
            const onThatDay = on(day);
            const count = `${onThatDay.length} ${onThatDay.length === 1 ? "event" : "events"}`;
            const words = inWords(day, { weekday: "long", day: "numeric", month: "long" });
            const outside = day.slice(0, 7) !== month;
            return (
              <button
                key={day}
                type="button"
                aria-label={[
                  words.replace(",", ""),
                  day === today && "today",
                  onThatDay.length > 0 && count,
                ]
                  .filter(Boolean)
                  .join(", ")}
                onClick={() => onPickDay(day)}
                className={`flex min-h-16 min-w-0 cursor-pointer flex-col items-stretch gap-1 rounded-field border-t border-border p-1 text-left ease-(--motion-ease) hover:bg-primary-tint motion-safe:transition-colors motion-safe:duration-(--motion-duration) @2xl:min-h-28 ${outside ? "text-muted" : "text-text"}`}
              >
                <span
                  className={`flex size-7 items-center justify-center self-center rounded-full font-semibold tabular-nums @2xl:self-start ${day === today ? "bg-primary text-on-primary" : ""}`}
                >
                  {Number(day.slice(8))}
                </span>
                <span className="hidden flex-col gap-0.5 @2xl:flex">
                  {onThatDay.slice(0, limit).map((event) => (
                    <span
                      key={event.id}
                      className={`truncate rounded-field border-l-3 px-1 text-badge ${tones[event.tone].fill} ${tones[event.tone].edge} ${event.struck ? "text-muted line-through" : ""}`}
                    >
                      {!event.allDay && dayOf(event.startsAt) === day && (
                        <span className="mr-1 font-semibold tabular-nums">
                          {clockOf(event.startsAt)}
                        </span>
                      )}
                      {event.title}
                    </span>
                  ))}
                  {onThatDay.length > limit && (
                    <span className="px-1 text-badge font-semibold">
                      +{onThatDay.length - limit} more
                    </span>
                  )}
                </span>
                <span aria-hidden className="flex flex-wrap justify-center gap-1 @2xl:hidden">
                  {[...new Map(onThatDay.map(({ kind, tone }) => [kind, tone]))].map(
                    ([kind, tone]) => (
                      <span key={kind} className={`size-2 rounded-full ${tones[tone].dot}`} />
                    ),
                  )}
                </span>
              </button>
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
