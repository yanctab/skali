import { ApiError, type Client } from "@skali/client";
import {
  Badge,
  Button,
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
import { useEffect, useRef, useState } from "react";
import { entryRefusal, writeEntry, type EntryValues, type Kind, type Wrong } from "./entries";
import { EntryForm } from "./EntryForm";
import type { AdminTeam } from "./TeamsTab";
import { teamsTexts } from "./texts";
import type { UserList } from "./UserForm";

/** A line of a team's page that was not read. */
interface UnreadText {
  line: string;
  /** It starts with a weekday, so it is a practice if it is anything. */
  practice: boolean;
}

/** Adds by hand what a line says to its team. */
type Add = (team: AdminTeam, kind: Kind, values: EntryValues) => Promise<Wrong | null>;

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
  added: number;
  updated: number;
  delisted: number;
  /** Delisted before, and on the list again. */
  returned: number;
  errors: string[];
  /** The names of the teams the run says something about. */
  teams: {
    added: string[];
    updated: string[];
    delisted: string[];
    returned: string[];
    without_coaches: string[];
    lost_coaches: string[];
    lost_practices: string[];
  };
  /** The lines that were not read, by team. */
  unread: { team_id: number; team: string; lines: UnreadText[] }[];
  /** The coaches that no one user's name was that of. */
  not_linked?: { team: string; coach: string; why: "no_user" | "several_users" }[];
  /** Of a run that is going only. */
  progress?: { read: number; left: number; current_page: string | null };
}

interface Runs {
  /** The server's clock, which elapsed time is counted to. */
  now: string;
  /** The latest first. */
  runs: Run[];
}

/** The mark of each status. */
const tones = {
  running: "primary",
  done: "secondary",
  done_with_errors: "accent",
  failed: "danger",
  interrupted: "neutral",
} as const;

/** How a status is said. */
function statusWord(status: Run["status"]): string {
  if (status === "running") return teamsTexts.syncing;
  if (status === "done") return teamsTexts.done;
  if (status === "done_with_errors") return teamsTexts.doneWithErrors;
  if (status === "failed") return teamsTexts.failed;
  return teamsTexts.interrupted;
}

/** Between two reads: often while a sync goes on, and now and then for one someone else starts. */
const WHILE_RUNNING = 1500;
const WHILE_IDLE = 10_000;

const date = dateFormat({ day: "numeric", month: "short" });
const clock = dateFormat({ hour: "2-digit", minute: "2-digit" });
const at = (time: string) => dayAndTime(date.format(new Date(time)), clock.format(new Date(time)));

function elapsed(from: string, to: string): string {
  const seconds = Math.max(0, Math.floor((Date.parse(to) - Date.parse(from)) / 1000));
  const minutes = Math.floor(seconds / 60);
  return minutes === 0 ? teamsTexts.seconds(seconds) : teamsTexts.minutes(minutes, seconds % 60);
}

function Lines({ lines }: { lines: string[] }) {
  return (
    <ul className="flex flex-col gap-1 wrap-anywhere">
      {lines.map((line, index) => (
        <li key={index}>{line}</li>
      ))}
    </ul>
  );
}

/** A list folded under how much of it there is; nothing when it is empty. */
function Folded({ summary, lines }: { summary: string; lines: string[] }) {
  if (lines.length === 0) return null;
  return (
    <details>
      <Summary>{summary}</Summary>
      <div className="mt-2">
        <Lines lines={lines} />
      </div>
    </details>
  );
}

function Failures({ errors }: { errors: string[] }) {
  return <Folded summary={teamsTexts.pagesFailed(errors.length)} lines={errors} />;
}

interface UnreadLineProps {
  line: UnreadText;
  /** Its team; undefined when it is gone, and null until the teams are read. */
  team: AdminTeam | undefined | null;
  /** Whether its form is open. */
  open: boolean;
  /** What was added from it, if anything. */
  added: string | null;
  /** Why an add did not work, when the form cannot set it right. */
  problem?: string | null;
  /** The roles the coaches have now. */
  roles?: string[];
  readUsers?: (name: string) => Promise<UserList>;
  onOpen: () => void;
  onCancel: () => void;
  onSave: (values: EntryValues) => Promise<Wrong | null>;
}

/**
 * A line that was not read, with the form of its team beside it when asked
 * for. The form takes nothing from the line.
 */
export function UnreadLine({
  line: { line, practice },
  team,
  open,
  added,
  problem,
  roles,
  readUsers,
  onOpen,
  onCancel,
  onSave,
}: UnreadLineProps) {
  const kind: Kind = practice ? "practice" : "coach";
  const button = useRef<HTMLDivElement>(null);
  const wasOpen = useRef(open);
  // The focus goes back to where the form was opened
  useEffect(() => {
    if (wasOpen.current && !open) button.current?.querySelector("button")?.focus();
    wasOpen.current = open;
  }, [open]);
  const writes = team && team.status !== "removed";
  const refused = useRef<HTMLDivElement>(null);
  // The form and its button may both be gone with the team
  useEffect(() => {
    if (problem) refused.current?.focus();
  }, [problem]);

  const beside = writes && open;
  const text = <p className="min-w-0 border-l-4 border-border pl-3 wrap-anywhere">{line}</p>;

  return (
    <li className="flex flex-col gap-2">
      {beside ? (
        // On a narrow screen the line stands over the form
        <div className="grid items-start gap-x-6 gap-y-3 md:grid-cols-[minmax(0,1fr)_minmax(0,1.6fr)]">
          {text}
          <EntryForm
            kind={kind}
            level="h3"
            heading={(kind === "coach" ? teamsTexts.addCoachTo : teamsTexts.addPracticeTo)(
              team.name,
            )}
            roles={roles}
            readUsers={readUsers}
            submitLabel={kind === "coach" ? teamsTexts.addCoach : teamsTexts.addPractice}
            onSave={onSave}
            onCancel={onCancel}
          />
        </div>
      ) : (
        <div className="flex items-start justify-between gap-x-4">
          {text}
          {writes && (
            // Raised by the button's own padding, to stand on the line's first line
            <div ref={button} className="-my-1 shrink-0">
              <Button variant="quiet" size="sm" onClick={onOpen}>
                {kind === "coach" ? teamsTexts.addCoach : teamsTexts.addPractice}
                <span className="sr-only"> {teamsTexts.fromLineTo(line, team.name)}</span>
              </Button>
            </div>
          )}
        </div>
      )}
      {/* There from the start, so that a screen reader hears it fill */}
      <p role="status" className={added ? "flex flex-wrap items-center gap-2" : "sr-only"}>
        {added && (
          <>
            <Badge>{teamsTexts.addedByHand}</Badge> {added}
          </>
        )}
      </p>
      {problem ? (
        <div ref={refused} tabIndex={-1}>
          <Message>{problem}</Message>
        </div>
      ) : team === undefined ? (
        <Hint>{teamsTexts.goneNothingAdded}</Hint>
      ) : (
        team?.status === "removed" && <Hint>{teamsTexts.removedRestoreFirst}</Hint>
      )}
    </li>
  );
}

/** The lines of the teams' pages that the sync could not read, each team's under its name. */
function Unread({ unread, teams, onAdd, readUsers }: UnreadProps & { unread: Run["unread"] }) {
  // A line is known by its team and its place among the team's lines
  const [open, setOpen] = useState<string | null>(null);
  const [added, setAdded] = useState<Record<string, string>>({});
  const [problems, setProblems] = useState<Record<string, string>>({});
  if (unread.length === 0) return null;
  const roles = [
    ...new Set((teams ?? []).flatMap((team) => team.coaches.map((coach) => coach.role))),
  ].filter(Boolean);

  async function save(key: string, team: AdminTeam, kind: Kind, values: EntryValues) {
    setProblems((before) => ({ ...before, [key]: "" }));
    const wrong = (await onAdd?.(team, kind, values)) ?? null;
    if (wrong?.field) return wrong;
    setOpen(null);
    if (wrong) setProblems((before) => ({ ...before, [key]: wrong.words }));
    else {
      const done =
        "name" in values
          ? teamsTexts.coachAdded(values.name.trim(), team.name)
          : teamsTexts.practiceAdded(team.name);
      setAdded((before) => ({ ...before, [key]: done }));
    }
    return null;
  }

  return (
    <div className="flex flex-col gap-2">
      <SectionTitle as="h3">{teamsTexts.linesNotRead}</SectionTitle>
      <Hint>{teamsTexts.linesNotReadHint}</Hint>
      <ul className="flex flex-col gap-4">
        {unread.map(({ team_id, team: name, lines }) => {
          const team = teams && teams.find((one) => one.id === team_id);
          return (
            <li key={team_id} className="flex flex-col gap-1">
              <p className="font-semibold wrap-anywhere">{name}</p>
              <ul className="flex flex-col gap-2">
                {lines.map((line, index) => {
                  const key = `${team_id}-${index}`;
                  return (
                    <UnreadLine
                      key={key}
                      line={line}
                      team={team}
                      roles={roles}
                      readUsers={readUsers}
                      open={open === key}
                      added={added[key] ?? null}
                      problem={problems[key]}
                      onOpen={() => setOpen(key)}
                      onCancel={() => setOpen(null)}
                      onSave={(values) =>
                        save(key, team!, line.practice ? "practice" : "coach", values)
                      }
                    />
                  );
                })}
              </ul>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

interface UnreadProps {
  /** Every team; null or left out until they are read. */
  teams?: AdminTeam[] | null;
  onAdd?: Add;
  readUsers?: (name: string) => Promise<UserList>;
}

/** Teams that had something from their page before, and now none of it. */
function Lost({ title, hint, teams }: { title: string; hint: string; teams: string[] }) {
  if (teams.length === 0) return null;
  return (
    <div className="flex flex-col gap-1">
      <SectionTitle as="h3">{title}</SectionTitle>
      <Hint>{hint}</Hint>
      <Lines lines={teams} />
    </div>
  );
}

/** The teams that left the list, which an admin decides about. */
function Delisted({ teams }: { teams: string[] }) {
  if (teams.length === 0) return null;
  return (
    <div className="flex flex-col gap-1">
      <SectionTitle as="h3">{teamsTexts.delisted}</SectionTitle>
      <Hint>{teamsTexts.delistedResultHint}</Hint>
      <Lines lines={teams} />
    </div>
  );
}

/**
 * The coaches the sync linked to no user. Those with a name that several users
 * have are open, as an admin has to say which one; the rest are folded.
 */
function NotLinked({ coaches }: { coaches: NonNullable<Run["not_linked"]> }) {
  if (coaches.length === 0) return null;
  const lines = (why: "no_user" | "several_users") =>
    coaches.filter((one) => one.why === why).map((one) => `${one.coach}, ${one.team}`);
  const several = lines("several_users");
  const nobody = lines("no_user");
  return (
    <div className="flex flex-col gap-2">
      <SectionTitle as="h3">{teamsTexts.notLinked}</SectionTitle>
      <Hint>{several.length > 0 ? teamsTexts.severalUsersHint : teamsTexts.noUserHint}</Hint>
      {several.length > 0 && <Lines lines={several} />}
      <Folded summary={teamsTexts.coachesNoUser(nobody.length)} lines={nobody} />
    </div>
  );
}

/** What a sync that stored changed and found, what needs a look first. */
function Result({ run, teams, onAdd, readUsers }: UnreadProps & { run: Run }) {
  const { added, updated, delisted, returned } = run.teams;
  const { without_coaches, lost_coaches, lost_practices } = run.teams;
  return (
    <div className="flex flex-col gap-6">
      <Figures
        figures={[
          { label: teamsTexts.added, value: run.added },
          { label: teamsTexts.updated, value: run.updated },
          { label: teamsTexts.pagesFailedLabel, value: run.errors.length },
          ...(run.delisted > 0 ? [{ label: teamsTexts.delisted, value: run.delisted }] : []),
        ]}
      />
      <Delisted teams={delisted} />
      <NotLinked coaches={run.not_linked ?? []} />
      <Unread unread={run.unread} teams={teams ?? null} onAdd={onAdd} readUsers={readUsers} />
      <Lost title={teamsTexts.hadCoaches} hint={teamsTexts.coachesLostHint} teams={lost_coaches} />
      <Lost
        title={teamsTexts.hadPractices}
        hint={teamsTexts.practicesLostHint}
        teams={lost_practices}
      />
      <div className="flex flex-col gap-2">
        <Failures errors={run.errors} />
        <Folded summary={teamsTexts.teamsAdded(added.length)} lines={added} />
        <Folded summary={teamsTexts.teamsUpdated(updated.length)} lines={updated} />
        <Folded summary={teamsTexts.teamsReturned(returned.length)} lines={returned} />
        <Folded
          summary={teamsTexts.teamsWithoutCoaches(without_coaches.length)}
          lines={without_coaches}
        />
      </div>
    </div>
  );
}

/** The latest run: how far it has come, or how it ended. It stays until the next one. */
export function Latest({
  run,
  now,
  teams,
  onAdd,
  readUsers,
}: UnreadProps & { run: Run; now: string }) {
  return (
    <div className="flex flex-col gap-3">
      {/* Only the state: figures that change each second are not read out */}
      <p role="status" className="flex flex-wrap items-center gap-2">
        <Badge tone={tones[run.status]}>{statusWord(run.status)}</Badge>
        {run.ended && <Hint as="span">{at(run.ended)}</Hint>}
      </p>
      {run.progress && (
        <>
          {/* Until the list is read, how many pages there are is not known */}
          {(run.progress.current_page || run.progress.read > 0) && (
            <Figures
              figures={[
                { label: teamsTexts.pagesRead, value: run.progress.read },
                { label: teamsTexts.pagesLeft, value: run.progress.left },
              ]}
            />
          )}
          <p>{teamsTexts.runningFor(elapsed(run.started, now))}</p>
          <div className="break-all">
            <Hint>
              {run.progress.current_page
                ? teamsTexts.nowAt(run.progress.current_page)
                : run.progress.read === 0
                  ? teamsTexts.readingList
                  : teamsTexts.storingTeams}
            </Hint>
          </div>
        </>
      )}
      {(run.status === "done" || run.status === "done_with_errors") && (
        // What was added from one sync's lines says nothing of the next one's
        <Result key={run.id} run={run} teams={teams} onAdd={onAdd} readUsers={readUsers} />
      )}
      {run.status === "failed" && (
        <p className="wrap-anywhere">
          <span>{run.errors.at(-1)}</span>
          <strong className="block">{teamsTexts.nothingChanged}</strong>
        </p>
      )}
      {run.status === "interrupted" && <p>{teamsTexts.cutOff}</p>}
    </div>
  );
}

export function History({ runs }: { runs: Run[] }) {
  return (
    <details>
      <Summary>{teamsTexts.history}</Summary>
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
                  ? teamsTexts.startedBySkali
                  : teamsTexts.startedBy(run.started_by_name!)
              }
              marks={<Badge tone={tones[run.status]}>{statusWord(run.status)}</Badge>}
            >
              <p>
                {run.ended
                  ? teamsTexts.ended(at(run.ended))
                  : run.status === "running"
                    ? teamsTexts.notEnded
                    : teamsTexts.noEnd}
              </p>
              {run.status !== "running" && (
                <p>
                  {[
                    teamsTexts.addedCount(run.added),
                    teamsTexts.updatedCount(run.updated),
                    run.delisted > 0 && teamsTexts.delistedCount(run.delisted),
                    run.returned > 0 && teamsTexts.returnedCount(run.returned),
                  ]
                    .filter(Boolean)
                    .join(", ")}
                  .
                </p>
              )}
              {run.status === "failed" ? (
                <p className="wrap-anywhere">{run.errors.at(-1)}</p>
              ) : (
                <Failures errors={run.errors} />
              )}
            </Row>
          ))}
        </RowList>
      </div>
    </details>
  );
}

interface StartProps {
  /** Whether the address of the team list is saved. */
  hasSource: boolean;
  running: boolean;
  /** The runs are not read yet, or a press is being answered. */
  waiting: boolean;
  /** A press was refused, and why is said below. */
  refused?: boolean;
  onStart: () => void;
}

/** Sync now, and why it is off when it is. */
export function Start({ hasSource, running, waiting, refused, onStart }: StartProps) {
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <Button disabled={!hasSource} aria-disabled={waiting || running} onClick={onStart}>
        {running ? teamsTexts.syncingButton : teamsTexts.syncNow}
      </Button>
      {running
        ? !refused && <Hint>{teamsTexts.alreadyRunning}</Hint>
        : !hasSource && <Hint>{teamsTexts.saveAddressFirst}</Hint>}
    </div>
  );
}

/** Why the server did not start a sync, by its reason. */
export function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  if (reason === "sync_running") return teamsTexts.notStartedRunning;
  if (reason === "no_source") return teamsTexts.notStartedNoSource;
  return teamsTexts.startUnsure;
}

interface SyncStatusProps {
  client: Client;
  moduleId: string;
  hasSource: boolean;
  /** Every team; null until they are read. */
  teams: AdminTeam[] | null;
  /** Reads them again, after a sync or an add has changed them. */
  reload: () => Promise<void>;
}

/** Sync now, the latest run and the runs before it, all as the server has them. */
export function SyncStatus({ client, moduleId, hasSource, teams, reload }: SyncStatusProps) {
  const [read, setRead] = useState<Runs | null>(null);
  const [unread, setUnread] = useState(false);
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
        const ran = running;
        running = answer.runs[0]?.status === "running";
        setRead(answer);
        setUnread(false);
        // What was refused no longer holds once the sync in the way has ended.
        // A dry run of the command shows no run, so its refusal stays
        if (ran && !running) setMessage(null);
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
      await client.postModule(moduleId, "/admin/sync", {});
    } catch (error) {
      setMessage(refusal(error));
    }
    setStarting(false);
    setPresses((count) => count + 1);
  }

  const latest = read?.runs[0];
  // Also one that started and ended between two reads of the runs
  const ended = latest && latest.status !== "running" ? latest.id : null;
  useEffect(() => {
    if (ended !== null) reload();
  }, [ended, reload]);

  const add: Add = async (team, kind, values) => {
    let wrong: Wrong | null = null;
    try {
      await writeEntry(client, moduleId, team.id, kind, null, values);
    } catch (error) {
      wrong = entryRefusal(error, team.name);
      if (wrong.field) return wrong;
    }
    await reload();
    return wrong;
  };

  return (
    <Panel>
      <SectionTitle icon={<RefreshCw size={20} />}>{teamsTexts.sync}</SectionTitle>
      <Start
        hasSource={hasSource}
        running={latest?.status === "running"}
        waiting={!read || starting}
        refused={message !== null}
        onStart={start}
      />
      {message && <Message>{message}</Message>}
      {unread && <Message>{teamsTexts.syncsLoadFailed}</Message>}
      {read && !latest && <p>{teamsTexts.noSyncYet}</p>}
      {read && latest && (
        <>
          <Latest
            run={latest}
            now={read.now}
            teams={teams}
            onAdd={add}
            readUsers={(name) =>
              client.readModule<UserList>(moduleId, `/admin/users?like=${encodeURIComponent(name)}`)
            }
          />
          <History runs={read.runs} />
        </>
      )}
    </Panel>
  );
}
