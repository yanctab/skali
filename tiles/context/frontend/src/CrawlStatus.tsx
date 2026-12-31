import { ApiError, type Client } from "@skali/client";
import {
  Badge,
  Button,
  Checkbox,
  Figures,
  Hint,
  LeadNote,
  Message,
  Panel,
  RefreshCw,
  Row,
  RowList,
  SectionTitle,
  Summary,
  dateFormat,
  dayAndTime,
} from "@skali/kit";
import { useEffect, useState } from "react";
import { contextTexts } from "./texts";

/** One run, as `GET /admin/runs` has it. */
interface Run {
  id: number;
  started: string;
  /** Null while it is going, and of one that was interrupted. */
  ended: string | null;
  /** A user's id; null when skali itself started it. */
  started_by: number | null;
  /** That user's display name; left out when skali started it. */
  started_by_name?: string;
  status: "running" | "done" | "done_with_errors" | "failed" | "interrupted";
  new: number;
  changed: number;
  unchanged: number;
  removed: number;
  errors: string[];
  /** Of a run that is going only. */
  progress?: { fetched: number; queue_left: number; current_page: string | null };
}

interface Runs {
  /** The server's clock, which elapsed time is counted to. */
  now: string;
  /** The latest first. */
  runs: Run[];
}

/** Each status's mark: the theme's roles stand for green, amber, red and grey. */
const tones = {
  running: "primary",
  done: "secondary",
  done_with_errors: "accent",
  failed: "danger",
  interrupted: "neutral",
} as const;

/** How each status is said. */
const word = (status: Run["status"]) =>
  ({
    running: contextTexts.statusRunning,
    done: contextTexts.statusDone,
    done_with_errors: contextTexts.statusDoneWithErrors,
    failed: contextTexts.statusFailed,
    interrupted: contextTexts.statusInterrupted,
  })[status];

/** Between two reads: often while a run goes on, and now and then for one someone else starts. */
const WHILE_RUNNING = 1500;
const WHILE_IDLE = 10_000;

const date = dateFormat({ day: "numeric", month: "short" });
const clock = dateFormat({ hour: "2-digit", minute: "2-digit" });
const at = (time: string) => dayAndTime(date.format(new Date(time)), clock.format(new Date(time)));

function elapsed(from: string, to: string): string {
  const seconds = Math.max(0, Math.floor((Date.parse(to) - Date.parse(from)) / 1000));
  const minutes = Math.floor(seconds / 60);
  return minutes === 0
    ? contextTexts.seconds(seconds)
    : contextTexts.minutes(minutes, seconds % 60);
}

/** The most errors listed; the rest are counted. */
const LISTED = 20;

/** What went wrong with single pages, folded under how much of it there is. */
function Errors({ errors }: { errors: string[] }) {
  if (errors.length === 0) return null;
  const more = errors.length - LISTED;
  return (
    <details>
      <Summary>{contextTexts.errorCount(errors.length)}</Summary>
      <ul className="mt-2 flex flex-col gap-1 wrap-anywhere">
        {errors.slice(0, LISTED).map((error, index) => (
          <li key={index}>{error}</li>
        ))}
      </ul>
      {more > 0 && (
        <div className="mt-1">
          <Hint>{contextTexts.andMore(more)}</Hint>
        </div>
      )}
    </details>
  );
}

/** A failed run's last error is why it failed; the others are pages'. */
function told(run: Run): { reason?: string; pages: string[] } {
  return run.status === "failed"
    ? { reason: run.errors.at(-1), pages: run.errors.slice(0, -1) }
    : { pages: run.errors };
}

function CountFigures({ run }: { run: Run }) {
  return (
    <Figures
      figures={[
        { label: contextTexts.newPages, value: run.new },
        { label: contextTexts.changedPages, value: run.changed },
        { label: contextTexts.unchangedPages, value: run.unchanged },
        { label: contextTexts.removedPages, value: run.removed },
      ]}
    />
  );
}

/** The latest run: how far it has come, or how it ended. It stays until the next one. */
export function Latest({ run, now }: { run: Run; now: string }) {
  // A run that failed partway may have stored pages before it did
  const untouched = run.new + run.changed + run.removed === 0;
  const { reason, pages } = told(run);
  return (
    <div className="flex flex-col gap-3">
      {/* Only the state: figures that change each second are not read out */}
      <p role="status" className="flex flex-wrap items-center gap-2">
        <Badge tone={tones[run.status]}>{word(run.status)}</Badge>
        {run.ended && <Hint as="span">{at(run.ended)}</Hint>}
      </p>
      {run.progress && (
        <>
          <Figures
            figures={[
              { label: contextTexts.pagesFetched, value: run.progress.fetched },
              { label: contextTexts.queueLeft, value: run.progress.queue_left },
            ]}
          />
          <p>{contextTexts.runningFor(elapsed(run.started, now))}</p>
          <div className="break-all">
            <Hint>
              {run.progress.current_page
                ? contextTexts.nowAt(run.progress.current_page)
                : contextTexts.readingRobots}
            </Hint>
          </div>
        </>
      )}
      {(run.status === "done" || run.status === "done_with_errors") && <CountFigures run={run} />}
      {run.status === "done_with_errors" && <Errors errors={pages} />}
      {run.status === "failed" && (
        <>
          <p className="wrap-anywhere">
            <span>{reason}</span>
            {untouched && <strong className="block">{contextTexts.nothingChanged}</strong>}
          </p>
          {!untouched && <CountFigures run={run} />}
          <Errors errors={pages} />
        </>
      )}
      {run.status === "interrupted" && <p>{contextTexts.cutOff}</p>}
    </div>
  );
}

export function History({ runs }: { runs: Run[] }) {
  return (
    <details>
      <Summary>{contextTexts.runHistory}</Summary>
      <div className="mt-3">
        <RowList>
          {runs.map((run) => (
            <Row
              key={run.id}
              lead={
                <>
                  <span>{clock.format(new Date(run.started))}</span>
                  <LeadNote>{date.format(new Date(run.started))}</LeadNote>
                </>
              }
              title={
                run.started_by === null
                  ? contextTexts.startedBySkali
                  : contextTexts.startedBy(run.started_by_name ?? "")
              }
              marks={<Badge tone={tones[run.status]}>{word(run.status)}</Badge>}
            >
              <p>
                {run.ended
                  ? contextTexts.endedAt(at(run.ended))
                  : run.status === "running"
                    ? contextTexts.notEnded
                    : contextTexts.noEnd}
              </p>
              <p>{contextTexts.counts(run.new, run.changed, run.unchanged, run.removed)}</p>
              {told(run).reason && <p className="wrap-anywhere">{told(run).reason}</p>}
              <Errors errors={told(run).pages} />
            </Row>
          ))}
        </RowList>
      </div>
    </details>
  );
}

/** Why the server did not start a run, by its reason. */
export function refusal(error: unknown): string {
  const refusals: Record<string, string> = {
    crawl_running: contextTexts.crawlAlreadyRunning,
    no_source: contextTexts.crawlNoSource,
  };
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? contextTexts.crawlUnsure;
}

interface CrawlStatusProps {
  client: Client;
  moduleId: string;
}

/** Crawl now, the latest run and the runs before it, all as the server has them. */
export function CrawlStatus({ client, moduleId }: CrawlStatusProps) {
  const [read, setRead] = useState<Runs | null>(null);
  const [unread, setUnread] = useState(false);
  const [all, setAll] = useState(false);
  const [starting, setStarting] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  // Counted up to read the runs at once, without waiting for the next time
  const [presses, setPresses] = useState(0);

  useEffect(() => {
    let left = false;
    let next: ReturnType<typeof setTimeout> | undefined;
    let running = false;
    async function poll() {
      try {
        const answer = await client.readModule<Runs>(moduleId, "/admin/runs");
        if (left) return;
        running = answer.runs[0]?.status === "running";
        setRead(answer);
        setUnread(false);
        // What was refused no longer holds once nothing is going
        if (!running)
          setMessage((said) => (said === contextTexts.crawlAlreadyRunning ? null : said));
      } catch {
        if (left) return;
        setUnread(true);
      }
      next = setTimeout(poll, running ? WHILE_RUNNING : WHILE_IDLE);
    }
    poll();
    return () => {
      left = true;
      clearTimeout(next);
    };
  }, [client, moduleId, presses]);

  async function start() {
    setMessage(null);
    setStarting(true);
    try {
      await client.postModule(moduleId, "/admin/crawl", { all });
    } catch (error) {
      setMessage(refusal(error));
    }
    setStarting(false);
    setPresses((count) => count + 1);
  }

  const latest = read?.runs[0];
  const running = latest?.status === "running";

  return (
    <Panel>
      <SectionTitle icon={<RefreshCw size={20} />}>{contextTexts.crawlHeading}</SectionTitle>
      <div className="flex flex-wrap items-center gap-4">
        <Button aria-disabled={!read || starting || running} onClick={start}>
          {running ? contextTexts.crawlingNow : contextTexts.crawlNow}
        </Button>
        <Checkbox
          label={contextTexts.everything}
          checked={all}
          aria-disabled={running}
          onChange={(event) => {
            if (!running) setAll(event.target.checked);
          }}
        />
      </div>
      {message && <Message>{message}</Message>}
      {unread && <Message>{contextTexts.runsLoadFailed}</Message>}
      {read && !latest && <p>{contextTexts.noRunYet}</p>}
      {read && latest && (
        <>
          <Latest run={latest} now={read.now} />
          <History runs={read.runs} />
        </>
      )}
    </Panel>
  );
}
