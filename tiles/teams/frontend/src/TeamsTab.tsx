import { ApiError, type Client } from "@skali/client";
import { Button, ConfirmDialog, Message, Panel, SectionTitle } from "@skali/kit";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { byGroup, type Team } from "./TeamsPage";

/** A team as `GET /admin/teams` has it. */
export interface AdminTeam extends Team {
  id: number;
  status: "active" | "delisted" | "removed";
}

/** Why a team was not removed or restored, by the server's reason. */
export function refusal(error: unknown, name: string): string {
  const reason = error instanceof ApiError ? error.reason : null;
  if (reason === "team_unknown") return `${name} is no longer there.`;
  if (reason === "team_not_removed") {
    return `${name} is not removed, so there is nothing to restore.`;
  }
  // The answer may have been lost, so it may have been done all the same
  return `That may not have worked for ${name}. Check the list below, then try again.`;
}

interface TeamsTabProps {
  client: Client;
  moduleId: string;
  /** Changes when the teams have to be read again. */
  refresh: number;
}

/** Every team for an admin, who takes away what is no team. */
export function TeamsTab({ client, moduleId, refresh }: TeamsTabProps) {
  const [teams, setTeams] = useState<AdminTeam[] | null>(null);
  const [failed, setFailed] = useState(false);
  // The team the open question is about
  const [asked, setAsked] = useState<AdminTeam | null>(null);
  // What the last removal or restore did, and why one did not
  const [said, setSaid] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const notice = useRef<HTMLParagraphElement>(null);
  const refused = useRef<HTMLDivElement>(null);

  // What is said is brought into view: the row whose button was pressed may
  // have moved, and the focus with it
  useEffect(() => {
    if (said) notice.current?.focus();
    if (message) refused.current?.focus();
  }, [said, message]);

  const load = useCallback(
    () =>
      client.readModule<{ teams: AdminTeam[] }>(moduleId, "/admin/teams").then(
        (answer) => {
          setTeams(answer.teams);
          setFailed(false);
        },
        () => setFailed(true),
      ),
    [client, moduleId],
  );

  useEffect(() => void load(), [load, refresh]);

  /** Does it, reads the teams as they are then, and says how it went. */
  async function change(team: AdminTeam, write: () => Promise<void>, done: string) {
    setSaid(null);
    setMessage(null);
    setWaiting(true);
    let why: string | null = null;
    try {
      await write();
    } catch (error) {
      why = refusal(error, team.name);
    }
    await load();
    setWaiting(false);
    if (why) setMessage(why);
    else setSaid(done);
  }

  const remove = (team: AdminTeam) =>
    change(
      team,
      () => client.writeModule(moduleId, "DELETE", `/admin/teams/${team.id}`),
      `${team.name} is removed. It is under Removed teams, further down.`,
    );
  const restore = (team: AdminTeam) =>
    change(
      team,
      () => client.writeModule(moduleId, "POST", `/admin/teams/${team.id}/restore`),
      `${team.name} is restored.`,
    );

  return (
    <div className="flex flex-col gap-4">
      {failed && <Message>The teams could not be loaded. Reload the page to try again.</Message>}
      {message && (
        <div ref={refused} tabIndex={-1}>
          <Message>{message}</Message>
        </div>
      )}
      {/* There from the start, so that a screen reader hears it fill */}
      <p ref={notice} role="status" tabIndex={-1} className={said ? "" : "sr-only"}>
        {said}
      </p>
      {teams && <Roster teams={teams} waiting={waiting} onRemove={setAsked} onRestore={restore} />}
      {asked && (
        <ConfirmDialog
          confirmLabel="Remove team"
          onConfirm={() => {
            setAsked(null);
            remove(asked);
          }}
          onCancel={() => setAsked(null)}
        >
          Remove {asked.name}? Members and LLMs no longer see it, and a sync leaves it out. You can
          restore it under Removed teams.
        </ConfirmDialog>
      )}
    </div>
  );
}

interface RosterProps {
  teams: AdminTeam[];
  /** A removal or restore is under way, and the buttons take no press. */
  waiting?: boolean;
  onRemove: (team: AdminTeam) => void;
  onRestore: (team: AdminTeam) => void;
}

/** The teams under their groups, and below them, apart, the removed ones. */
export function Roster({ teams, waiting = false, onRemove, onRestore }: RosterProps) {
  // Not `disabled`, which would drop the focus
  const press = (act: (team: AdminTeam) => void, team: AdminTeam) => () => {
    if (!waiting) act(team);
  };
  if (teams.length === 0) {
    return (
      <p>
        There are no teams yet. On the Svenskalag tab, save the address of the team list and press
        Sync now.
      </p>
    );
  }
  const listed = teams.filter((team) => team.status !== "removed");
  const removed = teams.filter((team) => team.status === "removed");

  return (
    <>
      {listed.length > 0 ? (
        <p className="text-muted">Remove what is not a team, such as a camp.</p>
      ) : (
        <p>Every team is removed, so members see none.</p>
      )}
      {byGroup(listed).map(({ group, heading, teams: inGroup }) => (
        <Panel key={group}>
          {heading && <SectionTitle as="h2">{heading}</SectionTitle>}
          <TeamRows teams={inGroup}>
            {(team) => (
              <Button
                variant="quiet"
                size="sm"
                aria-disabled={waiting}
                onClick={press(onRemove, team)}
              >
                Remove<span className="sr-only"> {team.name}</span>
              </Button>
            )}
          </TeamRows>
        </Panel>
      ))}
      {removed.length > 0 && (
        <Panel>
          <SectionTitle as="h2">Removed teams</SectionTitle>
          <p className="text-sm text-muted">
            Members and LLMs do not see these, and a sync does not read their pages.
          </p>
          <TeamRows teams={removed} withGroup>
            {(team) => (
              <Button
                variant="secondary"
                size="sm"
                aria-disabled={waiting}
                onClick={press(onRestore, team)}
              >
                Restore<span className="sr-only"> {team.name}</span>
              </Button>
            )}
          </TeamRows>
        </Panel>
      )}
    </>
  );
}

interface TeamRowsProps {
  teams: AdminTeam[];
  /** Each row names its group: for teams that do not stand under it. */
  withGroup?: boolean;
  /** What is done with a team. */
  children: (team: AdminTeam) => ReactNode;
}

/** A team a row, with its coaches and practices; on a narrow screen they stack. */
function TeamRows({ teams, withGroup = false, children }: TeamRowsProps) {
  return (
    <ul className="flex flex-col divide-y divide-border">
      {teams.map((team) => (
        <li
          key={team.id}
          className="grid items-start gap-x-6 gap-y-2 py-4 break-words first:pt-0 last:pb-0 md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(0,1.5fr)_6rem]"
        >
          <div>
            <p className="font-semibold">{team.name}</p>
            {withGroup && team.group && <p className="text-sm text-muted">{team.group}</p>}
          </div>
          {team.coaches.length === 0 ? (
            <p className="text-sm text-muted">No coach listed</p>
          ) : (
            <ul aria-label="Coaches" className="flex flex-col gap-1 text-sm">
              {team.coaches.map((coach, index) => (
                <li key={index}>
                  {coach.name} <span className="text-muted">{coach.role}</span>
                </li>
              ))}
            </ul>
          )}
          {team.practices.length === 0 ? (
            <p className="text-sm text-muted">No practice times listed</p>
          ) : (
            <ul aria-label="Practices" className="flex flex-col gap-1 text-sm">
              {team.practices.map(({ weekday, starts_at, ends_at, venue, note }, index) => (
                <li key={index}>
                  <span className="tabular-nums">
                    {weekday.charAt(0).toUpperCase() + weekday.slice(1)} {starts_at}–{ends_at}
                  </span>{" "}
                  <span className="text-muted">{[venue, note].filter(Boolean).join(", ")}</span>
                </li>
              ))}
            </ul>
          )}
          {/* Raised on a wide screen, to stand level with the row's first line */}
          <div className="justify-self-end md:-mt-1">{children(team)}</div>
        </li>
      ))}
    </ul>
  );
}
