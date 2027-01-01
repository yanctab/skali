import type { ReactNode } from "react";
import { Badge, Hint, LeadNote, Panel, Row, RowList, SectionTitle, inWords } from "@skali/kit";
import type { Draft, Suggestion } from "./requests";
import { clock, day, dayName, gameTitle, type CalendarEvent } from "./schedule";
import { calendarTexts } from "./texts";

/** A suggestion on one line. */
export function line({ date, from, to }: Suggestion): string {
  const time = !from
    ? calendarTexts.anyTime
    : to
      ? `${from}–${to}`
      : calendarTexts.gatheringTime(from);
  return `${dayName(date)}, ${time}`;
}

interface DraftListProps {
  drafts: Draft[];
  onOpen: (game: CalendarEvent) => void;
  /** What stands under the drafts: sending them. */
  children?: ReactNode;
}

/** The games the reader has collected to ask a new time for, each with its suggestions. */
export function DraftList({ drafts, onOpen, children }: DraftListProps) {
  return (
    <Panel>
      <div className="flex flex-col gap-4">
        <div>
          <SectionTitle as="h2">{calendarTexts.toAsk}</SectionTitle>
          <Hint>{calendarTexts.toAskHint}</Hint>
        </div>
        <RowList>
          {drafts.map(({ game, suggestions, comment }) => (
            <Row
              key={game.id}
              lead={
                <>
                  {inWords(day(game.starts_at), { day: "numeric", month: "short" })}
                  <LeadNote>{game.all_day ? calendarTexts.allDay : clock(game.starts_at)}</LeadNote>
                </>
              }
              title={gameTitle(game)}
              request={{ state: "draft" }}
              marks={<Badge>{game.team}</Badge>}
              onOpen={() => onOpen(game)}
            >
              <ol className="list-decimal pl-5">
                {suggestions.map((suggestion, index) => (
                  <li key={index}>{line(suggestion)}</li>
                ))}
              </ol>
              {comment && <p>{comment}</p>}
            </Row>
          ))}
        </RowList>
        {children}
      </div>
    </Panel>
  );
}
