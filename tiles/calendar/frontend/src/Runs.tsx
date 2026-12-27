import { Badge, LeadNote, Row, RowList } from "@skali/kit";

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

const triggers: Record<Run["trigger"], string> = {
  manual: "Sync now",
  cli: "Command",
  schedule: "Daily",
};

// In the words of the command
const reasons: Record<SkippedEvent["reason"], string> = {
  no_start: "no readable start",
  no_uid: "no uid",
  same_uid: "the uid of an earlier event",
  recurrence_not_understood: "recurrence not understood",
};

const results: Record<Run["result"], string> = {
  ok: "Synced",
  failed: "Failed",
  stopped: "Stopped",
};

function said({ result, added, updated, cancelled, deleted, error }: Run): string {
  const counts = `${added} added, ${updated} updated, ${cancelled} cancelled, ${deleted} deleted`;
  if (result === "ok") return `${counts}.`;
  if (result === "failed") return `Why: ${error}.`;
  return `Why: ${error}. It would have been ${counts}.`;
}

function shortDate(time: string, year?: "numeric"): string {
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    year,
    timeZone: "UTC",
  }).format(new Date(`${time.slice(0, 10)}T00:00:00Z`));
}

/** The events a sync could not read, when there are any. */
function Skipped({ skipped, skipped_count }: Run) {
  if (skipped_count === 0) return null;
  const leftOut = skipped_count - skipped.length;
  return (
    <>
      <p className="pt-1">
        {skipped_count} {skipped_count === 1 ? "event" : "events"} skipped:
      </p>
      <ul>
        {skipped.map(({ title, date, reason }, index) => (
          <li key={index}>
            {`${date ? shortDate(date, "numeric") : "no date"}, ${title}: ${reasons[reason]}`}
          </li>
        ))}
        {leftOut > 0 && <li>and {leftOut} more</li>}
      </ul>
    </>
  );
}

/** The last syncs of a source, the latest first. */
export function Runs({ runs }: { runs: Run[] }) {
  if (runs.length === 0) return <p className="text-muted">No syncs yet.</p>;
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
          title={results[run.result]}
          marks={
            <>
              <Badge>{triggers[run.trigger]}</Badge>
              {run.result !== "ok" && <Badge tone="danger">Nothing changed</Badge>}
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
