import { Badge, Row, RowList } from "@skali/kit";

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
}

const triggers: Record<Run["trigger"], string> = {
  manual: "Sync now",
  cli: "Command",
  schedule: "Daily",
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

function shortDate(time: string): string {
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    timeZone: "UTC",
  }).format(new Date(`${time.slice(0, 10)}T00:00:00Z`));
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
              <span className="font-semibold">{run.started_at.slice(11, 16)}</span>
              <span className="text-sm text-muted">{shortDate(run.started_at)}</span>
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
        </Row>
      ))}
    </RowList>
  );
}
