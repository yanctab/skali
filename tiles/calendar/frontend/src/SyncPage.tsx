import { ApiError } from "@skali/client";
import {
  Badge,
  Button,
  buttonClass,
  ConfirmDialog,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useRef, useState } from "react";
import { Runs, type Run } from "./Runs";

interface Source {
  id: number;
  name: string;
  sync_daily: boolean;
}

/** What `GET /sync/sources/{id}` answers, as far as it is shown here. */
interface Status {
  /** The last ten, the latest first. */
  runs: Run[];
}

/** Why the server did not sync, by its reason. */
const refusals: Record<string, string> = {
  sync_running: "A sync of this source is already running. Wait a minute, then try again.",
  source_unknown: "This source is no longer there. Reload the page.",
};

function refusal(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.status === 403) return "You may no longer sync the calendar.";
    const known = refusals[error.reason ?? ""];
    if (known) return known;
  }
  // The answer was lost, so the sync may well have run
  return "No answer came back, and the sync may or may not have run. Press Sync now to see.";
}

const events = (count: number) => `${count} ${count === 1 ? "event" : "events"}`;

/** The sources, each with its button and its runs. Only `/sync/...` is called. */
export function SyncPage({ client, moduleId }: TilePageProps) {
  const [sources, setSources] = useState<Source[] | null>(null);
  const [isAdmin, setIsAdmin] = useState(false);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.readModule<{ sources: Source[]; is_admin: boolean }>(moduleId, "/sync/sources").then(
      (answer) => {
        setSources(answer.sources);
        setIsAdmin(answer.is_admin);
      },
      () => setFailed(true),
    );
  }, [client, moduleId]);

  return (
    <PageLayout
      title="Sync calendar"
      actions={
        isAdmin && (
          <a
            href="/calendar/admin"
            className={`${buttonClass("ghost", "sm")} no-underline text-on-hero`}
          >
            Calendar settings
          </a>
        )
      }
    >
      <div className="flex max-w-2xl flex-col gap-4">
        {failed && (
          <Message>The sources could not be loaded. Reload the page to try again.</Message>
        )}
        {sources?.length === 0 && <p>No sources yet. An admin adds them in Calendar settings.</p>}
        {sources && sources.length > 0 && (
          <p>
            A sync reads a source's calendar and brings its events up to date. It goes on if you
            leave the page.
          </p>
        )}
        {sources?.map((source) => (
          <SourceSync
            key={source.id}
            source={source}
            sync={(confirm) =>
              client.postModule<Run>(moduleId, `/sync/sources/${source.id}`, { confirm })
            }
            read={() => client.readModule<Status>(moduleId, `/sync/sources/${source.id}`)}
          />
        ))}
      </div>
    </PageLayout>
  );
}

interface SourceSyncProps {
  source: Source;
  sync: (confirm: boolean) => Promise<Run>;
  read: () => Promise<Status>;
}

/** One source: whether it syncs daily, Sync now and its last runs. */
export function SourceSync({ source, sync, read }: SourceSyncProps) {
  const [status, setStatus] = useState<Status | null>(null);
  const [unread, setUnread] = useState(false);
  // Only the answer to the latest read counts
  const reads = useRef(0);
  const [running, setRunning] = useState(false);
  const [run, setRun] = useState<Run | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  // Whether the question after a stopped sync is open
  const [asking, setAsking] = useState(false);
  const button = useRef<HTMLDivElement>(null);
  // The button is off while a sync runs, and so loses the focus
  const refocus = useRef(false);

  useEffect(() => {
    if (running || asking || !refocus.current) return;
    refocus.current = false;
    button.current?.querySelector("button")?.focus();
  }, [running, asking]);

  function load() {
    const latest = ++reads.current;
    read().then(
      (answer) => {
        if (latest !== reads.current) return;
        setStatus(answer);
        setUnread(false);
      },
      () => latest === reads.current && setUnread(true),
    );
  }

  // Once, when the source appears
  useEffect(load, []);

  async function start(confirm: boolean) {
    setAsking(false);
    setRun(null);
    setMessage(null);
    setRunning(true);
    refocus.current = true;
    try {
      const ended = await sync(confirm);
      setRun(ended);
      setAsking(ended.result === "stopped");
    } catch (error) {
      setMessage(refusal(error));
    }
    // Also after a sync that was refused or not answered: the log says what ran
    load();
    setRunning(false);
  }

  return (
    <Panel>
      {/* One part of the panel, so that the status takes no room while empty */}
      <div>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex min-w-0 flex-col items-start gap-1">
            <SectionTitle as="h2">{source.name}</SectionTitle>
            <Badge>{source.sync_daily ? "Syncs daily" : "By hand only"}</Badge>
          </div>
          <div ref={button}>
            <Button disabled={running} onClick={() => start(false)}>
              {running ? "Syncing" : "Sync now"}
              <span className="sr-only"> {source.name}</span>
            </Button>
          </div>
        </div>
        {/* There from the start, so that a screen reader hears it fill */}
        <div role="status">
          {running && <p className="pt-3">Fetching the calendar. This can take a minute.</p>}
          {run?.result === "ok" && <p className="pt-3 font-semibold">Synced.</p>}
          {run?.result === "stopped" && (
            <p className="pt-3">
              <strong>Stopped, nothing is changed.</strong> The sync would have deleted{" "}
              {events(run.deleted)}.
            </p>
          )}
        </div>
      </div>
      {run?.result === "failed" && (
        <Message>The sync failed, nothing is changed: {run.error}.</Message>
      )}
      {message && <Message>{message}</Message>}
      {unread && (
        <Message>The syncs of {source.name} could not be loaded. Reload the page.</Message>
      )}
      {status && <Runs runs={status.runs} />}
      {asking && run && (
        <ConfirmDialog
          destructive
          confirmLabel="Delete and sync"
          onConfirm={() => start(true)}
          onCancel={() => setAsking(false)}
        >
          Syncing {source.name} would delete {events(run.deleted)}, more than half of those stored
          from 30 days ago on. Go on? The calendar is fetched again, so the number can differ.
        </ConfirmDialog>
      )}
    </Panel>
  );
}
