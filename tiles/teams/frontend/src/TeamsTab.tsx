import type { Client } from "@skali/client";
import { Button, Message, Panel, SectionTitle } from "@skali/kit";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { byGroup, type Team } from "./TeamsPage";

/** A team as `GET /admin/teams` has it. */
export interface AdminTeam extends Team {
  id: number;
  status: "active" | "delisted" | "removed";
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

  return (
    <div className="flex flex-col gap-4">
      {failed && <Message>The teams could not be loaded. Reload the page to try again.</Message>}
      {teams && <Roster teams={teams} onRemove={() => {}} onRestore={() => {}} />}
    </div>
  );
}

interface RosterProps {
  teams: AdminTeam[];
  onRemove: (team: AdminTeam) => void;
  onRestore: (team: AdminTeam) => void;
}

/** The teams under their groups, and below them, apart, the removed ones. */
export function Roster({ teams, onRemove, onRestore }: RosterProps) {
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
              <Button variant="quiet" onClick={() => onRemove(team)}>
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
              <Button variant="secondary" size="sm" onClick={() => onRestore(team)}>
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
          <div className="md:justify-self-end">{children(team)}</div>
        </li>
      ))}
    </ul>
  );
}
