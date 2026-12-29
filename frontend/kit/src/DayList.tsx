import { Badge } from "./Badge";
import { clockOf, dayOf, lastDay, longDay, type GridEvent } from "./calendar";
import { capitalised } from "./format";
import { Panel } from "./Panel";
import { LeadNote, Row, RowList } from "./RowList";
import { SectionTitle } from "./SectionTitle";
import { kitTexts } from "./texts";

/**
 * The events of some days as a list, day by day, each row led by its times. One
 * over more days stands once, on the first of them that is shown. It is what a
 * `TimeGrid` shows of a week where seven columns have no room.
 */
export function DayList({ days, events }: { days: string[]; events: GridEvent[] }) {
  const last = days[days.length - 1]!;
  const firstShown = (event: GridEvent) =>
    dayOf(event.startsAt) > days[0]! ? dayOf(event.startsAt) : days[0]!;
  const shown = events.filter(
    ({ startsAt, endsAt }) => dayOf(startsAt) <= last && lastDay(startsAt, endsAt) >= days[0]!,
  );
  if (shown.length === 0) return <p>{kitTexts.noEventsThisWeek}</p>;
  return (
    <div className="flex flex-col gap-6">
      {days.map((day) => {
        const onThatDay = shown.filter((event) => firstShown(event) === day);
        if (onThatDay.length === 0) return null;
        return (
          <section key={day} className="flex flex-col gap-2">
            <SectionTitle>{capitalised(longDay(day))}</SectionTitle>
            <Panel>
              <RowList>
                {onThatDay.map((event) => (
                  <DayRow key={event.id} event={event} />
                ))}
              </RowList>
            </Panel>
          </section>
        );
      })}
    </div>
  );
}

function DayRow({ event }: { event: GridEvent }) {
  const until = lastDay(event.startsAt, event.endsAt);
  const longer = until !== dayOf(event.startsAt);
  return (
    <Row
      lead={
        event.allDay ? (
          kitTexts.allDay
        ) : (
          <>
            {clockOf(event.startsAt)}
            {!longer && <LeadNote>{clockOf(event.endsAt)}</LeadNote>}
          </>
        )
      }
      title={event.title}
      clash={event.clash}
      request={event.request}
      colour={event.colour}
      struck={event.struck}
      onOpen={event.onOpen}
      marks={
        <>
          {event.struck && <Badge tone="danger">{kitTexts.cancelled}</Badge>}
          <Badge tone={event.tone}>{event.kind}</Badge>
        </>
      }
    >
      {longer && (
        <p>
          {kitTexts.until(
            [longDay(until), !event.allDay && clockOf(event.endsAt)].filter(Boolean).join(" "),
          )}
        </p>
      )}
      {event.detail && <p>{event.detail}</p>}
    </Row>
  );
}
