import { ApiError, type Client } from "@skali/client";
import {
  Archive,
  Badge,
  Button,
  ConfirmDialog,
  Hint,
  Message,
  Panel,
  SectionTitle,
  UserPlus,
  UserRoundX,
  Users,
} from "@skali/kit";
import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  dayName,
  entryPath,
  entryRefusal,
  writeEntry,
  type EntryValues,
  type Kind,
  type Wrong,
} from "./entries";
import { EntryForm } from "./EntryForm";
import { TeamForm, type TeamValues } from "./TeamForm";
import { byGroup, type Practice, type Team } from "./TeamsPage";

/** A coach or practice as `GET /admin/teams` has it. */
type AdminEntry<T> = T & {
  id: number;
  /** Added by hand, not read from Svenskalag. */
  manual: boolean;
};
type AdminCoach = AdminEntry<Team["coaches"][number]>;
type AdminPractice = AdminEntry<Practice>;

/** A team as `GET /admin/teams` has it. */
export interface AdminTeam extends Omit<Team, "coaches" | "practices"> {
  coaches: AdminCoach[];
  practices: AdminPractice[];
  id: number;
  status: "active" | "delisted" | "removed";
  /** Added by hand, not read from Svenskalag. */
  manual: boolean;
}

/** A team's coach or practice: a new one when `entry` is null. */
export interface EntryRef {
  kind: Kind;
  team: number;
  entry: number | null;
}

/**
 * Which form is open: the one for a new team, a manual team's, by its id, or
 * one of a coach or practice.
 */
export type Editing = "add" | number | EntryRef | null;

/** What marks the button that opens a form, so that it gets the focus back. */
function opener(editing: Editing): string {
  if (editing === null || typeof editing !== "object") return String(editing);
  return `${editing.kind}-${editing.team}-${editing.entry ?? "new"}`;
}

const isEntryOf = (editing: Editing, team: number) =>
  typeof editing === "object" && editing?.team === team;

/** Why nothing was done with a team, by the server's reason. */
export function refusal(error: unknown, name: string): string {
  const reason = error instanceof ApiError ? error.reason : null;
  if (reason === "team_unknown") return `${name} is no longer there.`;
  if (reason === "team_not_removed") {
    return `${name} is not removed, so there is nothing to restore.`;
  }
  if (reason === "team_not_delisted") {
    return `${name} is not delisted, so there is nothing to decide about it.`;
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
  /** Every team; null until they are read. */
  teams: AdminTeam[] | null;
  /** The last read of them did not work. */
  failed: boolean;
  /** Reads them again. */
  reload: () => Promise<void>;
}

/** Every team for an admin, who takes away what is no team and adds what is missing. */
export function TeamsTab({ client, moduleId, teams, failed, reload }: TeamsTabProps) {
  // The team, or its coach or practice, that the open question is about
  const [asked, setAsked] = useState<AdminTeam | null>(null);
  const [askedKeep, setAskedKeep] = useState<AdminTeam | null>(null);
  const [askedEntry, setAskedEntry] = useState<AskedEntry | null>(null);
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
    const button = `[data-opens="${opener(cancelled.current)}"]`;
    tab.current?.querySelector<HTMLElement>(button)?.focus();
    cancelled.current = null;
  }, [editing]);

  /** Opens a form, or with null cancels the open one. */
  function open(next: Editing) {
    cancelled.current = next === null ? editing : null;
    setEditing(next);
  }

  /**
   * Does it, reads the teams as they are then, and says how it went. What a
   * field of the form can set right is given back instead, and nothing else
   * happens.
   */
  async function change(
    write: () => Promise<void>,
    why: (error: unknown) => Wrong,
    done: string,
    after?: () => void,
  ): Promise<Wrong | null> {
    setSaid(null);
    setMessage(null);
    setWaiting(true);
    let wrong: Wrong | null = null;
    try {
      await write();
    } catch (error) {
      wrong = why(error);
      if (wrong.field) {
        setWaiting(false);
        return wrong;
      }
    }
    await reload();
    setWaiting(false);
    after?.();
    if (wrong) setMessage(wrong.words);
    else setSaid(done);
    return null;
  }

  const ofTeam =
    (name: string) =>
    (error: unknown): Wrong => ({
      // A blank name is the one thing the team's form can set right
      field: error instanceof ApiError && error.reason === "name_empty" ? "name" : null,
      words: refusal(error, name),
    });

  const takeAway = (team: AdminTeam) =>
    change(
      () => client.writeModule(moduleId, "DELETE", `/admin/teams/${team.id}`),
      ofTeam(team.name),
      team.manual
        ? `${team.name} is deleted.`
        : `${team.name} is removed. It is under Removed teams, further down.`,
      // Its forms, if one is open, go with it
      () => setEditing((open) => (open === team.id || isEntryOf(open, team.id) ? null : open)),
    );
  const keep = (team: AdminTeam) =>
    change(
      () => client.writeModule(moduleId, "POST", `/admin/teams/${team.id}/keep`),
      ofTeam(team.name),
      `${team.name} is kept as a team added by hand. It is with the other teams below.`,
    );
  const restore = (team: AdminTeam) =>
    change(
      () => client.writeModule(moduleId, "POST", `/admin/teams/${team.id}/restore`),
      ofTeam(team.name),
      `${team.name} is restored.`,
    );
  /** Adds a team, or changes the manual one given. */
  const save = async (team: AdminTeam | null, values: TeamValues) => {
    const name = values.name.trim();
    const wrong = await change(
      () =>
        team
          ? client.writeModule(moduleId, "PUT", `/admin/teams/${team.id}`, values)
          : client.writeModule(moduleId, "POST", "/admin/teams", values),
      ofTeam(name),
      `${name} is ${team ? "saved" : "added"}.`,
      () => setEditing(null),
    );
    return wrong?.words ?? null;
  };
  /** Adds a coach or practice, or changes the one given. */
  const saveEntry = (team: AdminTeam, kind: Kind, entry: number | null, values: EntryValues) => {
    const what = "name" in values ? values.name.trim() : "The practice";
    return change(
      () => writeEntry(client, moduleId, team.id, kind, entry, values),
      (error) => entryRefusal(error, team.name),
      entry === null ? `${what} is added to ${team.name}.` : `${what} is saved.`,
      () => setEditing(null),
    );
  };
  const deleteEntry = ({ team, kind, entry }: AskedEntry) =>
    change(
      () => client.writeModule(moduleId, "DELETE", entryPath(team.id, kind, entry.id)),
      (error) => entryRefusal(error, team.name),
      "name" in entry
        ? `${entry.name} is deleted from ${team.name}.`
        : `The practice of ${team.name} is deleted.`,
      // Its form, if open, goes with it
      () =>
        setEditing((open) =>
          opener(open) === opener({ kind, team: team.id, entry: entry.id }) ? null : open,
        ),
    );

  // Not above the first panel, where the band is
  const notices = (
    <>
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
    </>
  );

  return (
    <div ref={tab} className="flex flex-col gap-4">
      {teams ? (
        <Roster
          notices={notices}
          teams={teams}
          editing={editing}
          waiting={waiting}
          onEdit={open}
          onSave={save}
          onSaveEntry={saveEntry}
          onDeleteEntry={setAskedEntry}
          onRemove={setAsked}
          onKeep={setAskedKeep}
          onRestore={restore}
        />
      ) : (
        notices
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
      {askedKeep && (
        <KeepQuestion
          team={askedKeep}
          onConfirm={() => {
            setAskedKeep(null);
            keep(askedKeep);
          }}
          onCancel={() => setAskedKeep(null)}
        />
      )}
      {askedEntry && (
        <EntryQuestion
          {...askedEntry}
          onConfirm={() => {
            setAskedEntry(null);
            deleteEntry(askedEntry);
          }}
          onCancel={() => setAskedEntry(null)}
        />
      )}
    </div>
  );
}

/** A coach or practice that is about to be deleted. */
export interface AskedEntry {
  team: AdminTeam;
  kind: Kind;
  entry: AdminCoach | AdminPractice;
}

/** What is asked before a coach or practice is deleted. */
export function EntryQuestion({
  team,
  kind,
  entry,
  onConfirm,
  onCancel,
}: AskedEntry & { onConfirm: () => void; onCancel: () => void }) {
  return (
    <ConfirmDialog
      destructive
      confirmLabel={`Delete ${kind}`}
      onConfirm={onConfirm}
      onCancel={onCancel}
    >
      {"name" in entry
        ? `Delete ${entry.name} from ${team.name}? This cannot be undone.`
        : `Delete the practice ${dayName(entry.weekday)} ${entry.starts_at}–${entry.ends_at} of ${team.name}? This cannot be undone.`}
    </ConfirmDialog>
  );
}

interface QuestionProps {
  team: AdminTeam;
  onConfirm: () => void;
  onCancel: () => void;
}

/** What is asked before a delisted team is kept: it cannot be taken back. */
export function KeepQuestion({ team, onConfirm, onCancel }: QuestionProps) {
  return (
    <ConfirmDialog confirmLabel="Keep as manual team" onConfirm={onConfirm} onCancel={onCancel}>
      {`Keep ${team.name} as a manual team? Members and LLMs see it again, with its coaches and practices, and no sync changes it. If it returns to the team list, it is added as a team of its own.`}
    </ConfirmDialog>
  );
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
        : team.status === "delisted"
          ? `Remove ${team.name}? Members and LLMs do not see it, also if it comes back to the team list. You can restore it under Removed teams.`
          : `Remove ${team.name}? Members and LLMs no longer see it, and a sync leaves it out. You can restore it under Removed teams.`}
    </ConfirmDialog>
  );
}

interface RosterProps {
  /** What the last change did, or why one did not: shown in the first panel. */
  notices?: ReactNode;
  teams: AdminTeam[];
  editing: Editing;
  /** A change is under way, and the buttons of the rows take no press. */
  waiting?: boolean;
  /** Opens a form, or with null cancels the open one. */
  onEdit: (editing: Editing) => void;
  onSave: (team: AdminTeam | null, values: TeamValues) => Promise<string | null>;
  onSaveEntry: (
    team: AdminTeam,
    kind: Kind,
    entry: number | null,
    values: EntryValues,
  ) => Promise<Wrong | null>;
  onDeleteEntry: (asked: AskedEntry) => void;
  onRemove: (team: AdminTeam) => void;
  onKeep: (team: AdminTeam) => void;
  onRestore: (team: AdminTeam) => void;
}

/**
 * The delisted teams, which wait for a decision, then the teams under their
 * groups, and below them, apart, the removed ones.
 */
export function Roster({
  notices,
  teams,
  editing,
  waiting = false,
  onEdit,
  onSave,
  onSaveEntry,
  onDeleteEntry,
  onRemove,
  onKeep,
  onRestore,
}: RosterProps) {
  // Not `disabled`, which would drop the focus
  const press = (act: (team: AdminTeam) => void, team: AdminTeam) => () => {
    if (!waiting) act(team);
  };
  const listed = teams.filter((team) => team.status === "active");
  const delisted = teams.filter((team) => team.status === "delisted");
  const removed = teams.filter((team) => team.status === "removed");
  const groups = [...new Set([...listed, ...delisted].map((team) => team.group).filter(Boolean))];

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

  const roles = [...new Set(teams.flatMap((team) => team.coaches.map((coach) => coach.role)))];
  /** The open form of one of the team's coaches or practices, if any. */
  const entryForm = (team: AdminTeam, level: "h2" | "h3") => {
    if (typeof editing !== "object" || editing?.team !== team.id) return null;
    const { kind, entry } = editing;
    const list: (AdminCoach | AdminPractice)[] = kind === "coach" ? team.coaches : team.practices;
    const changed = list.find((one) => one.id === entry);
    // It is gone since the form was opened
    if (entry !== null && !changed) return null;
    return (
      <EntryForm
        key={opener(editing)}
        kind={kind}
        level={level}
        heading={entry === null ? `Add ${kind} to ${team.name}` : `Edit ${kind} of ${team.name}`}
        values={changed && valuesOf(changed)}
        roles={roles.filter(Boolean)}
        submitLabel={entry === null ? `Add ${kind}` : "Save changes"}
        onSave={(values) => onSaveEntry(team, kind, entry, values)}
        onCancel={() => onEdit(null)}
      />
    );
  };

  return (
    <>
      <Panel>
        <SectionTitle as="h2" icon={<UserPlus size={20} />}>
          Manage teams
        </SectionTitle>
        {notices}
        <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
          {teams.length === 0 ? (
            <p className="max-w-prose">
              There are no teams yet. On the Svenskalag tab, save the address of the team list and
              press Sync now, or add a team here by hand.
            </p>
          ) : listed.length > 0 ? (
            <p className="max-w-prose text-muted">
              Remove what is not a team, such as a camp. What you add by hand is marked; the rest
              comes from Svenskalag and is corrected there.
            </p>
          ) : delisted.length > 0 ? (
            <p>No team is active, so members see none.</p>
          ) : (
            <p>Every team is removed, so members see none.</p>
          )}
          {editing !== "add" && (
            <Button data-opens="add" onClick={() => onEdit("add")}>
              Add team
            </Button>
          )}
        </div>
      </Panel>
      {editing === "add" && <Panel>{form(null)}</Panel>}
      {delisted.length > 0 && (
        <Panel>
          <SectionTitle as="h2" icon={<UserRoundX size={20} />}>
            Delisted teams
          </SectionTitle>
          <div className="max-w-prose">
            <Hint>
              These are no longer on the team list, so members and LLMs do not see them. Remove one,
              or keep it as a team of your own. One that comes back to the list is shown again by
              itself.
            </Hint>
          </div>
          <TeamRows
            teams={delisted}
            withGroup
            choicesUnderName
            below={(team) => entryForm(team, "h3")}
            entries={{ onEdit, onDelete: onDeleteEntry }}
          >
            {(team) => (
              <>
                <Button
                  variant="secondary"
                  size="sm"
                  aria-disabled={waiting}
                  onClick={press(onKeep, team)}
                >
                  Keep as manual team<span className="sr-only"> {team.name}</span>
                </Button>
                <Button
                  variant="quiet"
                  size="sm"
                  aria-disabled={waiting}
                  onClick={press(onRemove, team)}
                >
                  Remove<span className="sr-only"> {team.name}</span>
                </Button>
              </>
            )}
          </TeamRows>
        </Panel>
      )}
      {byGroup(listed).map(({ group, heading, teams: inGroup }) => (
        <Panel key={group}>
          <SectionTitle as="h2" icon={<Users size={20} />}>
            {heading || "Teams"}
          </SectionTitle>
          <TeamRows
            teams={inGroup}
            instead={(team) => (editing === team.id ? form(team, "h3") : null)}
            below={(team) => entryForm(team, "h3")}
            entries={{ onEdit, onDelete: onDeleteEntry }}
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
          <SectionTitle as="h2" icon={<Archive size={20} />}>
            Removed teams
          </SectionTitle>
          <Hint>Members and LLMs do not see these, and a sync does not read their pages.</Hint>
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

/** The values that the form of a coach or practice starts with. */
function valuesOf(entry: AdminCoach | AdminPractice): EntryValues {
  if ("name" in entry) return { name: entry.name, role: entry.role };
  const { weekday, starts_at, ends_at, venue, note } = entry;
  return { weekday, starts_at, ends_at, venue, note };
}

/** What a row does with its coaches and practices. */
interface Entries {
  onEdit: (editing: Editing) => void;
  onDelete: (asked: AskedEntry) => void;
}

interface TeamRowsProps {
  teams: AdminTeam[];
  /** Each row names its group: for teams that do not stand under it. */
  withGroup?: boolean;
  /** What stands in a team's row in place of the team, if anything. */
  instead?: (team: AdminTeam) => ReactNode;
  /** What stands under a team in its row, if anything. */
  below?: (team: AdminTeam) => ReactNode;
  /**
   * What is done with a team stands under its name, not at the end of the row:
   * for choices too long for that.
   */
  choicesUnderName?: boolean;
  /** Left out where coaches and practices are only read. */
  entries?: Entries;
  /** What is done with a team. */
  children: (team: AdminTeam) => ReactNode;
}

/** A team a row, with its coaches and practices; on a narrow screen they stack. */
function TeamRows({
  teams,
  withGroup = false,
  instead,
  below,
  choicesUnderName = false,
  entries,
  children,
}: TeamRowsProps) {
  return (
    <ul className="flex flex-col divide-y divide-border">
      {teams.map((team) => {
        const under = below?.(team);
        return (
          <li key={team.id} className="py-4 first:pt-0 last:pb-0">
            {instead?.(team) ?? (
              <div className="grid grid-cols-[minmax(0,1fr)_auto] items-start gap-x-6 gap-y-3 wrap-anywhere md:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)_minmax(0,1.5fr)_9rem]">
                <div className={choicesUnderName ? "col-span-2 md:col-span-1" : undefined}>
                  <p className="font-semibold">{team.name}</p>
                  {withGroup && team.group && <Hint>{team.group}</Hint>}
                  {team.manual && <Badge>Added by hand</Badge>}
                  {choicesUnderName && (
                    <div className="mt-2 flex flex-wrap gap-y-1">{children(team)}</div>
                  )}
                </div>
                <EntryList
                  team={team}
                  kind="coach"
                  none="No coach listed"
                  items={team.coaches}
                  entries={entries}
                  named={(coach) => coach.name}
                >
                  {(coach) => (
                    <>
                      {coach.name} <span className="text-muted">{coach.role}</span>
                    </>
                  )}
                </EntryList>
                <EntryList
                  team={team}
                  kind="practice"
                  none="No practice times listed"
                  items={team.practices}
                  entries={entries}
                  named={(one) => `${dayName(one.weekday)} ${one.starts_at}`}
                >
                  {({ weekday, starts_at, ends_at, venue, note }) => (
                    <>
                      <span className="tabular-nums">
                        {dayName(weekday)} {starts_at}–{ends_at}
                      </span>{" "}
                      <span className="text-muted">{[venue, note].filter(Boolean).join(", ")}</span>
                    </>
                  )}
                </EntryList>
                {/* Level with the team's name, on a narrow screen too: under the practices it
                    would read as theirs. Raised to stand on the name's line */}
                {!choicesUnderName && (
                  <div className="col-start-2 row-start-1 -mt-1 flex gap-1 justify-self-end md:col-start-4">
                    {children(team)}
                  </div>
                )}
              </div>
            )}
            {under && <div className="mt-4 border-t border-border pt-4">{under}</div>}
          </li>
        );
      })}
    </ul>
  );
}

interface EntryListProps<T> {
  team: AdminTeam;
  kind: Kind;
  /** What is said when there are none. */
  none: string;
  items: T[];
  entries?: Entries;
  /** What tells one from the others, in the names of its buttons. */
  named: (item: T) => string;
  children: (item: T) => ReactNode;
}

/**
 * A team's coaches or practices. One added by hand is marked and can be
 * changed; at the foot, another is added.
 */
function EntryList<T extends AdminCoach | AdminPractice>({
  team,
  kind,
  none,
  items,
  entries,
  named,
  children,
}: EntryListProps<T>) {
  // Nothing is written for a removed team, which nobody sees
  const writes = team.status === "removed" ? undefined : entries;
  const ref = (entry: number | null): EntryRef => ({ kind, team: team.id, entry });
  return (
    <div className="col-span-2 flex min-w-0 flex-col items-start gap-1 md:col-span-1">
      {items.length === 0 ? (
        <p className="text-muted">{none}</p>
      ) : (
        <ul aria-label={kind === "coach" ? "Coaches" : "Practices"} className="flex flex-col gap-2">
          {items.map((item) => (
            <li key={item.id}>
              {children(item)}
              {item.manual && (
                <div className="flex flex-wrap items-center gap-x-1">
                  <span className="mr-1">
                    <Badge>Added by hand</Badge>
                  </span>
                  {writes && (
                    <>
                      <Button
                        variant="quiet"
                        size="sm"
                        data-opens={opener(ref(item.id))}
                        onClick={() => writes.onEdit(ref(item.id))}
                      >
                        Edit
                        <span className="sr-only">
                          {" "}
                          {kind} {named(item)} of {team.name}
                        </span>
                      </Button>
                      <Button
                        variant="quiet"
                        size="sm"
                        onClick={() => writes.onDelete({ team, kind, entry: item })}
                      >
                        Delete
                        <span className="sr-only">
                          {" "}
                          {kind} {named(item)} of {team.name}
                        </span>
                      </Button>
                    </>
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
      {writes && (
        // Pulled out by the button's own padding, to stand in line with the list
        <div className="-ml-3">
          <Button
            variant="quiet"
            size="sm"
            data-opens={opener(ref(null))}
            onClick={() => writes.onEdit(ref(null))}
          >
            Add {kind}
            <span className="sr-only"> to {team.name}</span>
          </Button>
        </div>
      )}
    </div>
  );
}
