import { Badge, Message, Row, RowList, Tabs } from "@skali/kit";
import { PlannedDates, type SyncDate } from "./PlannedDates";
import { SeasonConfig, type SourceSettings } from "./SeasonConfig";
import { clock, day, shortDate } from "./schedule";

/** One sync, as the log has it. The counts of a stopped one are of what it did not do. */
export interface Run {
  id: number;
  trigger: "manual" | "cli" | "schedule";
  /** A local time of the season's timezone, shown as written. */
  started_at: string;
  result: "ok" | "failed" | "stopped";
  added: number;
  updated: number;
  cancelled: number;
  deleted: number;
  error: string | null;
}

/** What `GET /sync/seasons/{id}` answers, as far as it is shown here. */
export interface Status {
  source: SourceSettings | null;
  sync_dates: SyncDate[];
  /** The last ten, the latest first. */
  runs: Run[];
}

const triggers: Record<Run["trigger"], string> = {
  manual: "Sync now",
  cli: "Command",
  schedule: "Planned date",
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

function Runs({ runs }: { runs: Run[] }) {
  if (runs.length === 0) return <p>No syncs yet.</p>;
  return (
    <RowList>
      {runs.map((run) => (
        <Row
          key={run.id}
          lead={
            <>
              <span className="font-semibold">{clock(run.started_at)}</span>
              <span className="text-sm text-muted">{shortDate(day(run.started_at))}</span>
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

interface SeasonStatusProps {
  name: string;
  /** Null until it is read. */
  status: Status | null;
  /** The last read of it did not work: what is shown may be behind. */
  failed: boolean;
}

/** Whether a season is current: its last syncs, sync dates and source, to be read only. */
export function SeasonStatus({ name, status, failed }: SeasonStatusProps) {
  return (
    <>
      {failed && (
        <Message>
          The syncs, dates and source of {name} could not be loaded. Reload the page to try again.
        </Message>
      )}
      {status && (
        <Tabs
          label={`About ${name}`}
          tabs={[
            { id: "runs", label: "Syncs", content: <Runs runs={status.runs} /> },
            {
              id: "dates",
              label: "Sync dates",
              content: <PlannedDates dates={status.sync_dates} />,
            },
            { id: "source", label: "Source", content: <SeasonConfig source={status.source} /> },
          ]}
        />
      )}
    </>
  );
}
