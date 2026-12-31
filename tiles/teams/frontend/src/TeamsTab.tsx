import { ApiError, type Client } from "@skali/client";
import {
  Archive,
  Badge,
  Button,
  capitalised,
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
import { teamsTexts } from "./texts";
import { UserForm, type User, type UserList } from "./UserForm";

/** A coach or practice as `GET /admin/teams` has it. */
type AdminEntry<T> = T & {
  id: number;
  /** Added by hand, not read from Svenskalag. */
  manual: boolean;
};
type AdminCoach = AdminEntry<Team["coaches"][number]> & {
  /** The account they are linked to. */
  user: User | null;
  /** It has no name of its own: `name` is the user's. */
  from_user?: boolean;
};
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

/** The form that gives a coach their user. */
export interface UserRef {
  kind: "user";
  team: number;
  entry: number;
}

/**
 * Which form is open: the one for a new team, a manual team's, by its id, one
 * of a coach or practice, or the one of a coach's user.
 */
export type Editing = "add" | number | EntryRef | UserRef | null;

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
  if (reason === "team_unknown") return teamsTexts.teamGone(name);
  if (reason === "team_not_removed") return teamsTexts.teamNotRemoved(name);
  if (reason === "team_not_delisted") return teamsTexts.teamNotDelisted(name);
  if (reason === "team_crawled") return teamsTexts.teamCrawled(name);
  if (reason === "name_empty") return teamsTexts.teamNeedsName;
  // The answer may have been lost, so it may have been done all the same
  return teamsTexts.teamUnsure(name);
}

/**
 * What the last action did, or why it did not. It stays at the foot of the
 * screen: seen wherever the action was, without the page being moved.
 */
export function Said({ said, refused }: { said: string | null; refused: string | null }) {
  return (
    <div className={said || refused ? "sticky bottom-4 z-10" : "sr-only"}>
      {refused && <Message>{refused}</Message>}
      {/* There from the start, so that a screen reader hears it fill */}
      <div role="status">{said && <Panel>{said}</Panel>}</div>
    </div>
  );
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
  const [editing, setEditing] = useState<Editing>(null);
  const tab = useRef<HTMLDivElement>(null);
  // The form that was closed, whose button gets the focus back; `still` after a
  // save, when the page is not to be moved
  const closed = useRef<{ form: Editing; still: boolean } | null>(null);

  useEffect(() => {
    if (editing !== null || closed.current === null) return;
    const { form, still } = closed.current;
    const button = `[data-opens="${opener(form)}"]`;
    tab.current?.querySelector<HTMLElement>(button)?.focus({ preventScroll: still });
    closed.current = null;
  }, [editing]);

  /** Opens a form, or with null cancels the open one. */
  function open(next: Editing) {
    closed.current = next === null ? { form: editing, still: false } : null;
    // What was said of the last action is over
    setSaid(null);
    setMessage(null);
    setEditing(next);
  }

  /** Closes the form whose save is done. */
  function close() {
    closed.current = { form: editing, still: true };
    setEditing(null);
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
      team.manual ? teamsTexts.teamDeleted(team.name) : teamsTexts.teamRemoved(team.name),
      // Its forms, if one is open, go with it
      () => setEditing((open) => (open === team.id || isEntryOf(open, team.id) ? null : open)),
    );
  const keep = (team: AdminTeam) =>
    change(
      () => client.writeModule(moduleId, "POST", `/admin/teams/${team.id}/keep`),
      ofTeam(team.name),
      teamsTexts.teamKept(team.name),
    );
  const restore = (team: AdminTeam) =>
    change(
      () => client.writeModule(moduleId, "POST", `/admin/teams/${team.id}/restore`),
      ofTeam(team.name),
      teamsTexts.teamRestored(team.name),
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
      team ? teamsTexts.teamSaved(name) : teamsTexts.teamAdded(name),
      close,
    );
    return wrong?.words ?? null;
  };
  /** Adds a coach or practice, or changes the one given. */
  const saveEntry = (team: AdminTeam, kind: Kind, entry: number | null, values: EntryValues) => {
    const done = () => {
      if (!("name" in values)) {
        return entry === null ? teamsTexts.practiceAdded(team.name) : teamsTexts.practiceSaved;
      }
      const name = values.name.trim();
      return entry === null ? teamsTexts.coachAdded(name, team.name) : teamsTexts.coachSaved(name);
    };
    return change(
      () => writeEntry(client, moduleId, team.id, kind, entry, values),
      (error) => entryRefusal(error, team.name),
      done(),
      close,
    );
  };
  const deleteEntry = ({ team, kind, entry }: AskedEntry) =>
    change(
      () => client.writeModule(moduleId, "DELETE", entryPath(team.id, kind, entry.id)),
      (error) => entryRefusal(error, team.name),
      "name" in entry
        ? teamsTexts.coachDeleted(entry.name, team.name)
        : teamsTexts.practiceDeleted(team.name),
      // Its form, if open, goes with it
      () =>
        setEditing((open) =>
          opener(open) === opener({ kind, team: team.id, entry: entry.id }) ? null : open,
        ),
    );

  // Not above the first panel, where the band is
  const notices = failed && <Message>{teamsTexts.loadFailed}</Message>;

  const userPath = (team: AdminTeam, coach: AdminCoach) =>
    `${entryPath(team.id, "coach", coach.id)}/user`;
  /** Changes a coach's link, and closes its form. */
  const changeLink = (
    team: AdminTeam,
    write: () => Promise<void>,
    done: string,
  ): Promise<unknown> => change(write, (error) => entryRefusal(error, team.name), done, close);
  const links: Links = {
    readUsers: (name) =>
      client.readModule<UserList>(moduleId, `/admin/users?like=${encodeURIComponent(name)}`),
    onLink: (team, coach, user) =>
      changeLink(
        team,
        () => client.writeModule(moduleId, "PUT", userPath(team, coach), { user }),
        teamsTexts.userLinked(coach.name),
      ),
    onRegister: (team, coach, newPerson) =>
      changeLink(
        team,
        () =>
          client.writeModule(moduleId, "POST", userPath(team, coach), { new_person: newPerson }),
        teamsTexts.userRegisteredAndLinked(coach.name),
      ),
    onUnlink: (team, coach) =>
      changeLink(
        team,
        () => client.writeModule(moduleId, "DELETE", userPath(team, coach)),
        teamsTexts.linkRemoved(coach.name),
      ),
  };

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
          links={links}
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
      {/* Last, so that it can stay at the foot of the screen */}
      <Said said={said} refused={message} />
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
      confirmLabel={kind === "coach" ? teamsTexts.deleteCoach : teamsTexts.deletePractice}
      onConfirm={onConfirm}
      onCancel={onCancel}
    >
      {"name" in entry
        ? teamsTexts.askDeleteCoach(entry.name, team.name)
        : teamsTexts.askDeletePractice(
            teamsTexts.dayAndTime(dayName(entry.weekday), `${entry.starts_at}–${entry.ends_at}`),
            team.name,
          )}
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
    <ConfirmDialog confirmLabel={teamsTexts.keepAsManual} onConfirm={onConfirm} onCancel={onCancel}>
      {teamsTexts.askKeep(team.name)}
    </ConfirmDialog>
  );
}

/** What is asked before a team is deleted, or removed. */
export function Question({ team, onConfirm, onCancel }: QuestionProps) {
  return (
    <ConfirmDialog
      destructive={team.manual}
      confirmLabel={team.manual ? teamsTexts.deleteTeam : teamsTexts.removeTeam}
      onConfirm={onConfirm}
      onCancel={onCancel}
    >
      {team.manual
        ? teamsTexts.askDeleteTeam(team.name)
        : team.status === "delisted"
          ? teamsTexts.askRemoveDelisted(team.name)
          : teamsTexts.askRemove(team.name)}
    </ConfirmDialog>
  );
}

/** What is done with the links of the coaches to users. */
export interface Links {
  readUsers: (name: string) => Promise<UserList>;
  onLink: (team: AdminTeam, coach: AdminCoach, user: number) => Promise<unknown>;
  onRegister: (team: AdminTeam, coach: AdminCoach, newPerson: boolean) => Promise<unknown>;
  onUnlink: (team: AdminTeam, coach: AdminCoach) => Promise<unknown>;
}

interface RosterProps {
  links: Links;
  /** That the teams could not be read: shown in the first panel. */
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
  links,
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
      heading={team ? teamsTexts.editTeam(team.name) : teamsTexts.addTeam}
      values={{ name: team?.name ?? "", group: team?.group ?? "" }}
      groups={groups}
      submitLabel={team ? teamsTexts.saveChanges : teamsTexts.addTeam}
      onSave={(values) => onSave(team, values)}
      onCancel={() => onEdit(null)}
    />
  );

  const roles = [...new Set(teams.flatMap((team) => team.coaches.map((coach) => coach.role)))];
  /** The open form of one of the team's coaches or practices, if any. */
  const entryForm = (team: AdminTeam, level: "h2" | "h3") => {
    if (typeof editing !== "object" || editing?.team !== team.id) return null;
    if (editing.kind === "user") {
      const coach = team.coaches.find((one) => one.id === editing.entry);
      // It is gone since the form was opened
      if (!coach) return null;
      return (
        <UserForm
          key={opener(editing)}
          level={level}
          coach={coach}
          readUsers={links.readUsers}
          onLink={(user) => links.onLink(team, coach, user)}
          onRegister={(newPerson) => links.onRegister(team, coach, newPerson)}
          onUnlink={() => links.onUnlink(team, coach)}
          onCancel={() => onEdit(null)}
        />
      );
    }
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
        heading={
          entry === null
            ? (kind === "coach" ? teamsTexts.addCoachTo : teamsTexts.addPracticeTo)(team.name)
            : (kind === "coach" ? teamsTexts.editCoachOf : teamsTexts.editPracticeOf)(team.name)
        }
        values={changed && valuesOf(changed)}
        roles={roles.filter(Boolean)}
        readUsers={links.readUsers}
        submitLabel={
          entry !== null
            ? teamsTexts.saveChanges
            : kind === "coach"
              ? teamsTexts.addCoach
              : teamsTexts.addPractice
        }
        onSave={(values) => onSaveEntry(team, kind, entry, values)}
        onCancel={() => onEdit(null)}
      />
    );
  };

  return (
    <>
      <Panel>
        <SectionTitle as="h2" icon={<UserPlus size={20} />}>
          {teamsTexts.manageTeams}
        </SectionTitle>
        {notices}
        <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
          {teams.length === 0 ? (
            <p className="max-w-prose">{teamsTexts.emptyRoster}</p>
          ) : listed.length > 0 ? (
            <p className="max-w-prose text-muted">{teamsTexts.rosterIntro}</p>
          ) : delisted.length > 0 ? (
            <p>{teamsTexts.noneActive}</p>
          ) : (
            <p>{teamsTexts.allRemoved}</p>
          )}
          {editing !== "add" && (
            <Button data-opens="add" onClick={() => onEdit("add")}>
              {teamsTexts.addTeam}
            </Button>
          )}
        </div>
      </Panel>
      {editing === "add" && <Panel>{form(null)}</Panel>}
      {delisted.length > 0 && (
        <Panel>
          <SectionTitle as="h2" icon={<UserRoundX size={20} />}>
            {teamsTexts.delistedTeams}
          </SectionTitle>
          <div className="max-w-prose">
            <Hint>{teamsTexts.delistedHint}</Hint>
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
                  {teamsTexts.keepAsManual}
                  <span className="sr-only"> {team.name}</span>
                </Button>
                <Button
                  variant="quiet"
                  size="sm"
                  aria-disabled={waiting}
                  onClick={press(onRemove, team)}
                >
                  {teamsTexts.remove}
                  <span className="sr-only"> {team.name}</span>
                </Button>
              </>
            )}
          </TeamRows>
        </Panel>
      )}
      {byGroup(listed).map(({ group, heading, teams: inGroup }) => (
        <Panel key={group}>
          <SectionTitle as="h2" icon={<Users size={20} />}>
            {heading || teamsTexts.title}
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
                    {teamsTexts.edit}
                    <span className="sr-only"> {team.name}</span>
                  </Button>
                )}
                <Button
                  variant="quiet"
                  size="sm"
                  aria-disabled={waiting}
                  onClick={press(onRemove, team)}
                >
                  {team.manual ? teamsTexts.delete : teamsTexts.remove}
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
            {teamsTexts.removedTeams}
          </SectionTitle>
          <Hint>{teamsTexts.removedHint}</Hint>
          <TeamRows teams={removed} withGroup>
            {(team) => (
              <Button
                variant="secondary"
                size="sm"
                aria-disabled={waiting}
                onClick={press(onRestore, team)}
              >
                {teamsTexts.restore}
                <span className="sr-only"> {team.name}</span>
              </Button>
            )}
          </TeamRows>
        </Panel>
      )}
    </>
  );
}

/** The values that the form of a coach or practice starts with. */
export function valuesOf(entry: AdminCoach | AdminPractice): EntryValues {
  if ("name" in entry) {
    const { name, role, user, from_user } = entry;
    // With the user picked, the server writes no name
    return from_user && user ? { name, role, user: user.id } : { name, role };
  }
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
                  {team.manual && <Badge>{teamsTexts.teamAddedByHand}</Badge>}
                  {team.status !== "removed" && team.coaches.some((coach) => !coach.user) && (
                    <p>
                      <Badge tone="accent">{teamsTexts.coachWithoutUser}</Badge>
                    </p>
                  )}
                  {choicesUnderName && (
                    <div className="mt-2 flex flex-wrap gap-y-1">{children(team)}</div>
                  )}
                </div>
                <EntryList
                  team={team}
                  kind="coach"
                  none={teamsTexts.noCoach}
                  items={team.coaches}
                  entries={entries}
                  named={(coach) => coach.name}
                >
                  {(coach) => (
                    <>
                      {coach.name} <span className="text-muted">{coach.role}</span>
                      {entries && team.status !== "removed" && (
                        <CoachUser team={team} coach={coach} onEdit={entries.onEdit} />
                      )}
                    </>
                  )}
                </EntryList>
                <EntryList
                  team={team}
                  kind="practice"
                  none={teamsTexts.noPractices}
                  items={team.practices}
                  entries={entries}
                  named={(one) => teamsTexts.dayAndTime(dayName(one.weekday), one.starts_at)}
                >
                  {({ weekday, starts_at, ends_at, venue, note }) => (
                    <>
                      <span className="tabular-nums">
                        {capitalised(dayName(weekday))} {starts_at}–{ends_at}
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

/** The user of a coach, or that there is none, with the way to the form. */
function CoachUser({
  team,
  coach,
  onEdit,
}: {
  team: AdminTeam;
  coach: AdminCoach;
  onEdit: (editing: Editing) => void;
}) {
  const ref: UserRef = { kind: "user", team: team.id, entry: coach.id };
  return (
    <div className="flex flex-wrap items-center gap-x-1">
      <span className="mr-1">
        {coach.user ? (
          <span className="text-muted">{teamsTexts.linkedTo(coach.user.name)}</span>
        ) : (
          <Badge tone="accent">{teamsTexts.noUser}</Badge>
        )}
      </span>
      <Button variant="quiet" size="sm" data-opens={opener(ref)} onClick={() => onEdit(ref)}>
        {coach.user ? teamsTexts.changeUser : teamsTexts.linkUser}
        <span className="sr-only"> {teamsTexts.forCoach(coach.name, team.name)}</span>
      </Button>
    </div>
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
  /** Which entry a button is about, after its own word. */
  const of = (item: T) =>
    (kind === "coach" ? teamsTexts.coachOfTeam : teamsTexts.practiceOfTeam)(named(item), team.name);
  return (
    <div className="col-span-2 flex min-w-0 flex-col items-start gap-1 md:col-span-1">
      {items.length === 0 ? (
        <p className="text-muted">{none}</p>
      ) : (
        <ul
          aria-label={kind === "coach" ? teamsTexts.coaches : teamsTexts.practices}
          className="flex flex-col gap-2"
        >
          {items.map((item) => (
            <li key={item.id}>
              {children(item)}
              {item.manual && (
                <div className="flex flex-wrap items-center gap-x-1">
                  <span className="mr-1">
                    <Badge>{teamsTexts.addedByHand}</Badge>
                  </span>
                  {writes && (
                    <>
                      <Button
                        variant="quiet"
                        size="sm"
                        data-opens={opener(ref(item.id))}
                        onClick={() => writes.onEdit(ref(item.id))}
                      >
                        {teamsTexts.edit}
                        <span className="sr-only"> {of(item)}</span>
                      </Button>
                      <Button
                        variant="quiet"
                        size="sm"
                        onClick={() => writes.onDelete({ team, kind, entry: item })}
                      >
                        {teamsTexts.delete}
                        <span className="sr-only"> {of(item)}</span>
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
            {kind === "coach" ? teamsTexts.addCoach : teamsTexts.addPractice}
            <span className="sr-only"> {teamsTexts.toTeam(team.name)}</span>
          </Button>
        </div>
      )}
    </div>
  );
}
