import { Badge, LeadNote, Row, RowList, inWords } from "@skali/kit";
import { calendarTexts } from "./texts";

/** One sync, as the log has it. The counts of a stopped one are of what it did not do. */
export interface Run {
  id: number;
  trigger: "manual" | "cli" | "schedule";
  /** A local time of the club's timezone, shown as written. */
  started_at: string;
  result: "ok" | "failed" | "stopped";
  added: number;
  updated: number;
  cancelled: number;
  deleted: number;
  error: string | null;
  /** The first of the events that could not be read. */
  skipped: SkippedEvent[];
  skipped_count: number;
}

export interface SkippedEvent {
  title: string;
  /** Absent when the event has no start that can be read. */
  date: string | null;
  reason: "no_start" | "no_uid" | "same_uid" | "recurrence_not_understood";
}

// Asked for where they are shown: the language is not known before
function triggered(trigger: Run["trigger"]): string {
  if (trigger === "manual") return calendarTexts.syncNow;
  return trigger === "cli" ? calendarTexts.byCommand : calendarTexts.byDaily;
}

// In the words of the command
function skippedFor(reason: SkippedEvent["reason"]): string {
  return {
    no_start: calendarTexts.skippedNoStart,
    no_uid: calendarTexts.skippedNoUid,
    same_uid: calendarTexts.skippedSameUid,
    recurrence_not_understood: calendarTexts.skippedRecurrence,
  }[reason];
}

function resulted(result: Run["result"]): string {
  if (result === "ok") return calendarTexts.resultOk;
  return result === "failed" ? calendarTexts.resultFailed : calendarTexts.resultStopped;
}

function said({ result, added, updated, cancelled, deleted, error }: Run): string {
  const counts = calendarTexts.runCounts(added, updated, cancelled, deleted);
  if (result === "ok") return `${counts}.`;
  if (result === "failed") return calendarTexts.runWhy(error);
  return calendarTexts.runWhyStopped(error, counts);
}

function shortDate(time: string, year?: "numeric"): string {
  return inWords(time.slice(0, 10), { day: "numeric", month: "short", year });
}

/** The events a sync could not read, when there are any. */
function Skipped({ skipped, skipped_count }: Run) {
  if (skipped_count === 0) return null;
  const leftOut = skipped_count - skipped.length;
  return (
    <>
      <p className="pt-1">{calendarTexts.eventsSkipped(skipped_count)}</p>
      <ul>
        {skipped.map(({ title, date, reason }, index) => (
          <li key={index}>
            {`${date ? shortDate(date, "numeric") : calendarTexts.noDate}, ${title}: ${skippedFor(reason)}`}
          </li>
        ))}
        {leftOut > 0 && <li>{calendarTexts.andMore(leftOut)}</li>}
      </ul>
    </>
  );
}

/** The last syncs of a source, the latest first. */
export function Runs({ runs }: { runs: Run[] }) {
  if (runs.length === 0) return <p className="text-muted">{calendarTexts.noSyncs}</p>;
  return (
    <RowList>
      {runs.map((run) => (
        <Row
          key={run.id}
          lead={
            <>
              {run.started_at.slice(11, 16)}
              <LeadNote>{shortDate(run.started_at)}</LeadNote>
            </>
          }
          title={resulted(run.result)}
          marks={
            <>
              <Badge>{triggered(run.trigger)}</Badge>
              {run.result !== "ok" && <Badge tone="danger">{calendarTexts.nothingChanged}</Badge>}
            </>
          }
        >
          {said(run)}
          <Skipped {...run} />
        </Row>
      ))}
    </RowList>
  );
}
