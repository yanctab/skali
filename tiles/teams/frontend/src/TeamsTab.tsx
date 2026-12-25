import { ApiError, type Client } from "@skali/client";
import { Badge, Button, ConfirmDialog, Message, Panel, SectionTitle } from "@skali/kit";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { TeamForm, type TeamValues } from "./TeamForm";
import { byGroup, type Team } from "./TeamsPage";

/** A team as `GET /admin/teams` has it. */
export interface AdminTeam extends Team {
  id: number;
  status: "active" | "delisted" | "removed";
  /** Added by hand, not read from Svenskalag. */
  manual: boolean;
}

/** Which form is open: the one for a new team, or a manual team's, by its id. */
export type Editing = "add" | number | null;

/** Why nothing was done with a team, by the server's reason. */
export function refusal(error: unknown, name: string): string {
  const reason = error instanceof ApiError ? error.reason : null;
  if (reason === "team_unknown") return `${name} is no longer there.`;
  if (reason === "team_not_removed") {
    return `${name} is not removed, so there is nothing to restore.`;
  }
  if (reason === "team_crawled") {
    return `${name} comes from Svenskalag. Change it there, and the next sync brings it here.`;
  }
  if (reason === "name_empty") return "A team needs a name. Write one and try again.";
  // The answer may have been lost, so it may have been done all the same
  return `That may not have worked for ${name}. Check the list below, then try again.`;
}

interface TeamsTabProps {
  client: Client;
  moduleId: string;
  /** Changes when the teams have to be read again. */
  refresh: number;
}

/** Every team for an admin, who takes away what is no team and adds what is missing. */
export function TeamsTab({ client, moduleId, refresh }: TeamsTabProps) {
  const [teams, setTeams] = useState<AdminTeam[] | null>(null);
  const [failed, setFailed] = useState(false);
  // The team the open question is about
  const [asked, setAsked] = useState<AdminTeam | null>(null);
  // What the last change did, and why one did not
  const [said, setSaid] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const notice = useRef<HTMLParagraphElement>(null);
  const refused = useRef<HTMLDivElement>(null);
  const [editing, setEditing] = useState<Editing>(null);
  const tab = useRef<HTMLDivElement>(null);
  // The form that was cancelled, whose button gets the focus back
  const cancelled = useRef<Editing>(null);

  // What is said is brought into view: the row whose button was pressed may
  // have moved, and the focus with it
  useEffect(() => {
    if (said) notice.current?.focus();
    if (message) refused.current?.focus();
  }, [said, message]);

  useEffect(() => {
    if (editing !== null || cancelled.current === null) return;
    tab.current?.querySelector<HTMLElement>(`[data-opens="${cancelled.current}"]`)?.focus();
    cancelled.current = null;
  }, [editing]);

  /** Opens a form, or with null cancels the open one. */
  function open(next: Editing) {
    cancelled.current = next === null ? editing : null;
    setEditing(next);
  }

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

  /**
   * Does it, reads the teams as they are then, and says how it went. A blank
   * name is given back instead, for the form to say, and nothing else happens.
   */
  async function change(
    name: string,
    write: () => Promise<void>,
    done: string,
    after?: () => void,
  ): Promise<string | null> {
    setSaid(null);
    setMessage(null);
    setWaiting(true);
    let why: string | null = null;
    try {
      await write();
    } catch (error) {
      why = refusal(error, name);
      if (error instanceof ApiError && error.reason === "name_empty") {
        setWaiting(false);
        return why;
      }
    }
    await load();
    setWaiting(false);
    after?.();
    if (why) setMessage(why);
    else setSaid(done);
    return null;
  }

  const takeAway = (team: AdminTeam) =>
    change(
      team.name,
      () => client.writeModule(moduleId, "DELETE", `/admin/teams/${team.id}`),
      team.manual
        ? `${team.name} is deleted.`
        : `${team.name} is removed. It is under Removed teams, further down.`,
      // Its form, if open, goes with it
      () => setEditing((open) => (open === team.id ? null : open)),
    );
  const restore = (team: AdminTeam) =>
    change(
      team.name,
      () => client.writeModule(moduleId, "POST", `/admin/teams/${team.id}/restore`),
      `${team.name} is restored.`,
    );
  /** Adds a team, or changes the manual one given. */
  const save = (team: AdminTeam | null, values: TeamValues) => {
    const name = values.name.trim();
    return change(
      name,
      () =>
        team
          ? client.writeModule(moduleId, "PUT", `/admin/teams/${team.id}`, values)
          : client.writeModule(moduleId, "POST", "/admin/teams", values),
      `${name} is ${team ? "saved" : "added"}.`,
      () => setEditing(null),
    );
  };

  return (
    <div ref={tab} className="flex flex-col gap-4">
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
      {teams && (
        <Roster
          teams={teams}
          editing={editing}
          waiting={waiting}
          onEdit={open}
          onSave={save}
          onRemove={setAsked}
          onRestore={restore}
        />
      )}
      {asked && (
        <Question
          team={asked}
          onConfirm={() => {
            setAsked(null);
            takeAway(asked);
          }}
          onCancel={() => setAsked(null)}
        />
      )}
    </div>
  );
}

interface QuestionProps {
  team: AdminTeam;
  onConfirm: () => void;
  onCancel: () => void;
}

/** What is asked before a team is deleted, or removed. */
export function Question({ team, onConfirm, onCancel }: QuestionProps) {
  return (
    <ConfirmDialog
      destructive={team.manual}
      confirmLabel={team.manual ? "Delete team" : "Remove team"}
      onConfirm={onConfirm}
      onCancel={onCancel}
    >
      {team.manual
        ? `Delete ${team.name} for good? This cannot be undone.`
        : `Remove ${team.name}? Members and LLMs no longer see it, and a sync leaves it out. You can restore it under Removed teams.`}
    </ConfirmDialog>
  );
}

interface RosterProps {
  teams: AdminTeam[];
  editing: Editing;
  /** A change is under way, and the buttons of the rows take no press. */
  waiting?: boolean;
  /** Opens a form, or with null cancels the open one. */
  onEdit: (editing: Editing) => void;
  onSave: (team: AdminTeam | null, values: TeamValues) => Promise<string | null>;
  onRemove: (team: AdminTeam) => void;
  onRestore: (team: AdminTeam) => void;
}

/** The teams under their groups, and below them, apart, the removed ones. */
export function Roster({
  teams,
  editing,
  waiting = false,
  onEdit,
  onSave,
  onRemove,
  onRestore,
}: RosterProps) {
  // Not `disabled`, which would drop the focus
  const press = (act: (team: AdminTeam) => void, team: AdminTeam) => () => {
    if (!waiting) act(team);
  };
  const listed = teams.filter((team) => team.status !== "removed");
  const removed = teams.filter((team) => team.status === "removed");
  const groups = [...new Set(listed.map((team) => team.group).filter(Boolean))];

  const form = (team: AdminTeam | null, level: "h2" | "h3" = "h2") => (
    <TeamForm
      level={level}
      heading={team ? `Edit ${team.name}` : "Add team"}
      values={{ name: team?.name ?? "", group: team?.group ?? "" }}
      groups={groups}
      submitLabel={team ? "Save changes" : "Add team"}
      onSave={(values) => onSave(team, values)}
      onCancel={() => onEdit(null)}
    />
  );

  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
        {teams.length === 0 ? (
          <p className="max-w-prose">
            There are no teams yet. On the Svenskalag tab, save the address of the team list and
            press Sync now, or add a team here by hand.
          </p>
        ) : listed.length > 0 ? (
          <p className="max-w-prose text-muted">
            Remove what is not a team, such as a camp. A name or group from Svenskalag is corrected
            there.
          </p>
        ) : (
          <p>Every team is removed, so members see none.</p>
        )}
        {editing !== "add" && (
          <Button data-opens="add" onClick={() => onEdit("add")}>
            Add team
          </Button>
        )}
      </div>
      {editing === "add" && <Panel>{form(null)}</Panel>}
      {byGroup(listed).map(({ group, heading, teams: inGroup }) => (
        <Panel key={group}>
          {heading && <SectionTitle as="h2">{heading}</SectionTitle>}
          <TeamRows
            teams={inGroup}
            instead={(team) => (editing === team.id ? form(team, heading ? "h3" : "h2") : null)}
          >
            {(team) => (
              <>
                {team.manual && (
                  <Button
                    variant="quiet"
                    size="sm"
                    data-opens={team.id}
                    onClick={() => onEdit(team.id)}
                  >
                    Edit<span className="sr-only"> {team.name}</span>
                  </Button>
                )}
                <Button
                  variant="quiet"
                  size="sm"
                  aria-disabled={waiting}
                  onClick={press(onRemove, team)}
                >
                  {team.manual ? "Delete" : "Remove"}
                  <span className="sr-only"> {team.name}</span>
                </Button>
              </>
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
  /** What stands in a team's row in place of the team, if anything. */
  instead?: (team: AdminTeam) => ReactNode;
  /** What is done with a team. */
  children: (team: AdminTeam) => ReactNode;
}

/** A team a row, with its coaches and practices; on a narrow screen they stack. */
function TeamRows({ teams, withGroup = false, instead, children }: TeamRowsProps) {
  return (
    <ul className="flex flex-col divide-y divide-border">
      {teams.map((team) => (
        <li key={team.id} className="py-4 first:pt-0 last:pb-0">
          {instead?.(team) ?? (
            <div className="grid items-start gap-x-6 gap-y-2 break-words md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(0,1.5fr)_9rem]">
              <div>
                <p className="font-semibold">{team.name}</p>
                {withGroup && team.group && <p className="text-sm text-muted">{team.group}</p>}
                {team.manual && <Badge>Added by hand</Badge>}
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
              <div className="flex gap-1 justify-self-end md:-mt-1">{children(team)}</div>
            </div>
          )}
        </li>
      ))}
    </ul>
  );
}
