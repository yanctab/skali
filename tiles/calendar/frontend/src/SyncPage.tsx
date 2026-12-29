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
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Runs, type Run } from "./Runs";
import { TeamsFirst, useTeamsSettingsOpen } from "./TeamsFirst";
import { calendarTexts } from "./texts";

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

/** Why the server did not sync; `teamsOpen` whether the person may open the teams settings. */
export function refusal(error: unknown, teamsOpen = false): ReactNode {
  if (error instanceof ApiError) {
    if (error.status === 403) return calendarTexts.mayNotSync;
    if (error.reason === "teams_first") return <TeamsFirst teamsOpen={teamsOpen} />;
    if (error.reason === "sync_running") return calendarTexts.syncRunning;
    if (error.reason === "source_unknown") return calendarTexts.sourceUnknown;
  }
  // The answer was lost, so the sync may well have run
  return calendarTexts.syncUnanswered;
}

/** The sources, each with its button and its runs. Only `/sync/...` is called. */
export function SyncPage({ client, moduleId }: TilePageProps) {
  const [sources, setSources] = useState<Source[] | null>(null);
  const [isAdmin, setIsAdmin] = useState(false);
  const [failed, setFailed] = useState(false);
  const teamsOpen = useTeamsSettingsOpen(client);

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
      title={calendarTexts.syncTitle}
      lead={calendarTexts.syncLead}
      actions={
        isAdmin && (
          <a
            href="/calendar/admin"
            className={`${buttonClass("ghost", "sm")} no-underline text-on-hero`}
          >
            {calendarTexts.calendarSettings}
          </a>
        )
      }
    >
      <div className="flex max-w-2xl flex-col gap-4">
        {sources?.length === 0 && (
          <Panel>
            <p>{calendarTexts.noSourcesToSync}</p>
          </Panel>
        )}
        {sources?.map((source) => (
          <SourceSync
            key={source.id}
            source={source}
            teamsOpen={teamsOpen}
            sync={(confirm) =>
              client.postModule<Run>(moduleId, `/sync/sources/${source.id}`, { confirm })
            }
            read={() => client.readModule<Status>(moduleId, `/sync/sources/${source.id}`)}
          />
        ))}
        {failed && <Message>{calendarTexts.syncSourcesUnread}</Message>}
      </div>
    </PageLayout>
  );
}

interface SourceSyncProps {
  source: Source;
  /** Whether the person may open the teams settings, to be linked to them. */
  teamsOpen?: boolean;
  sync: (confirm: boolean) => Promise<Run>;
  read: () => Promise<Status>;
}

/** One source: whether it syncs daily, Sync now and its last runs. */
export function SourceSync({ source, sync, read, teamsOpen = false }: SourceSyncProps) {
  const [status, setStatus] = useState<Status | null>(null);
  const [unread, setUnread] = useState(false);
  // Only the answer to the latest read counts
  const reads = useRef(0);
  const [running, setRunning] = useState(false);
  const [run, setRun] = useState<Run | null>(null);
  const [message, setMessage] = useState<ReactNode>(null);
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
      setMessage(refusal(error, teamsOpen));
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
            <Badge>{source.sync_daily ? calendarTexts.syncsDaily : calendarTexts.byHandOnly}</Badge>
          </div>
          <div ref={button}>
            <Button disabled={running} onClick={() => start(false)}>
              {running ? calendarTexts.syncing : calendarTexts.syncNow}
              <span className="sr-only"> {source.name}</span>
            </Button>
          </div>
        </div>
        {/* There from the start, so that a screen reader hears it fill */}
        <div role="status">
          {running && <p className="pt-3">{calendarTexts.syncFetching}</p>}
          {run?.result === "ok" && <p className="pt-3 font-semibold">{calendarTexts.syncDone}</p>}
          {run?.result === "stopped" && (
            <p className="pt-3">
              <strong>{calendarTexts.syncStopped}</strong>{" "}
              {calendarTexts.syncWouldDelete(run.deleted)}
            </p>
          )}
        </div>
      </div>
      {run?.result === "failed" && <Message>{calendarTexts.syncFailed(run.error)}</Message>}
      {message && <Message>{message}</Message>}
      {unread && <Message>{calendarTexts.syncsUnread(source.name)}</Message>}
      {status && <Runs runs={status.runs} />}
      {asking && run && (
        <ConfirmDialog
          destructive
          confirmLabel={calendarTexts.deleteAndSync}
          onConfirm={() => start(true)}
          onCancel={() => setAsking(false)}
        >
          {calendarTexts.askSyncDeleting(source.name, run.deleted)}
        </ConfirmDialog>
      )}
    </Panel>
  );
}
