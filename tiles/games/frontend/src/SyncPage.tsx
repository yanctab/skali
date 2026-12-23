import { ApiError } from "@skali/client";
import {
  Button,
  buttonClass,
  ConfirmDialog,
  Figures,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useRef, useState } from "react";
import { longDate } from "./schedule";
import { SeasonStatus, type Run, type Status } from "./SeasonStatus";

interface Season {
  id: number;
  name: string;
  starts_on: string;
  ends_on: string;
  source_set: boolean;
}

/** Why the server did not sync, by its reason. */
const refusals: Record<string, string> = {
  sync_running: "A sync of this season is already running. Wait a minute, then try again.",
  no_source: "This season has no calendar address. An admin sets it in Games settings.",
  season_unknown: "This season is no longer there. Reload the page.",
};

function refusal(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.status === 403) return "You may no longer sync games.";
    const known = refusals[error.reason ?? ""];
    if (known) return known;
  }
  // The answer was lost, so the sync may well have run
  return "No answer came back, and the sync may or may not have run. Press Sync now to see.";
}

const games = (count: number) => `${count} ${count === 1 ? "game" : "games"}`;

/** The seasons, each with its button and its status. Only `/sync/...` is called: see the tile's README. */
export function SyncPage({ client, moduleId }: TilePageProps) {
  const [seasons, setSeasons] = useState<Season[] | null>(null);
  const [isAdmin, setIsAdmin] = useState(false);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.readModule<{ seasons: Season[]; is_admin: boolean }>(moduleId, "/sync/seasons").then(
      (answer) => {
        setSeasons(answer.seasons);
        setIsAdmin(answer.is_admin);
      },
      () => setFailed(true),
    );
  }, [client, moduleId]);

  return (
    <PageLayout
      title="Sync games"
      actions={
        isAdmin && (
          <a
            href="/games/admin"
            className={`${buttonClass("ghost", "sm")} no-underline text-on-hero`}
          >
            Games settings
          </a>
        )
      }
    >
      <div className="flex max-w-2xl flex-col gap-4">
        {failed && (
          <Message>The seasons could not be loaded. Reload the page to try again.</Message>
        )}
        {seasons?.length === 0 && <p>No seasons yet. An admin adds them in Games settings.</p>}
        {seasons && seasons.length > 0 && (
          <p>
            A sync reads the season's calendar and brings its games up to date. It goes on if you
            leave the page.
          </p>
        )}
        {seasons?.map((season) => (
          <SeasonSync
            key={season.id}
            season={season}
            sync={(confirm) =>
              client.postModule<Run>(moduleId, `/sync/seasons/${season.id}`, { confirm })
            }
            read={() => client.readModule<Status>(moduleId, `/sync/seasons/${season.id}`)}
          />
        ))}
      </div>
    </PageLayout>
  );
}

interface SeasonSyncProps {
  season: Season;
  sync: (confirm: boolean) => Promise<Run>;
  read: () => Promise<Status>;
}

function SeasonSync({ season, sync, read }: SeasonSyncProps) {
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

  // Once, when the season appears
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
          <div>
            <SectionTitle as="h2">{season.name}</SectionTitle>
            <p className="text-sm text-muted">
              {longDate(season.starts_on)} to {longDate(season.ends_on)}
            </p>
          </div>
          <div ref={button}>
            <Button disabled={running || !season.source_set} onClick={() => start(false)}>
              {running ? "Syncing" : "Sync now"}
              <span className="sr-only"> {season.name}</span>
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
              {games(run.deleted)}.
            </p>
          )}
        </div>
      </div>
      {!season.source_set && (
        <p className="text-muted">No calendar address yet. An admin sets it in Games settings.</p>
      )}
      {run?.result === "ok" && (
        <Figures
          figures={[
            { label: "Added", value: run.added },
            { label: "Updated", value: run.updated },
            { label: "Cancelled", value: run.cancelled },
            { label: "Deleted", value: run.deleted },
          ]}
        />
      )}
      {run?.result === "failed" && (
        <Message>The sync failed, nothing is changed: {run.error}.</Message>
      )}
      {message && <Message>{message}</Message>}
      <SeasonStatus name={season.name} status={status} failed={unread} />
      {asking && run && (
        <ConfirmDialog
          destructive
          confirmLabel="Delete and sync"
          onConfirm={() => start(true)}
          onCancel={() => setAsking(false)}
        >
          Syncing {season.name} would delete {games(run.deleted)}, more than half of those stored
          for these days. Go on? The calendar is fetched again, so the number can differ.
        </ConfirmDialog>
      )}
    </Panel>
  );
}
