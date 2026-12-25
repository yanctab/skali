import {
  Message,
  PageLayout,
  Panel,
  Row,
  RowList,
  SectionTitle,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useState } from "react";

export interface Practice {
  /** In English and lower case, such as `monday`. */
  weekday: string;
  starts_at: string;
  ends_at: string;
  /** Empty when there is none, as is `note`. */
  venue: string;
  note: string;
}

export interface Team {
  name: string;
  /** Empty for a team under no heading. */
  group: string;
  coaches: { name: string; role: string }[];
  /** From Monday to Sunday. */
  practices: Practice[];
}

export function TeamsPage({ client, moduleId }: TilePageProps) {
  const [teams, setTeams] = useState<Team[] | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.readModule<{ teams: Team[] }>(moduleId, "/teams").then(
      (answer) => setTeams(answer.teams),
      () => setFailed(true),
    );
  }, [client, moduleId]);

  return (
    <PageLayout title="Teams">
      {failed && <Message>The teams could not be loaded. Reload the page to try again.</Message>}
      {teams && <TeamList teams={teams} />}
    </PageLayout>
  );
}

/**
 * The teams by their group, both in the order they are given in, each group
 * with the heading it stands under, which may be none.
 */
export function byGroup<T extends { group: string }>(teams: T[]) {
  const groups = new Map<string, T[]>();
  for (const team of teams) {
    const group = groups.get(team.group);
    if (group) group.push(team);
    else groups.set(team.group, [team]);
  }
  return [...groups].map(([group, inGroup]) => ({
    group,
    // Beside named groups, the rest would read as part of the one above
    heading: group || (groups.size > 1 ? "Other teams" : ""),
    teams: inGroup,
  }));
}

/** The teams under their group headings, both in the order they are given in. */
export function TeamList({ teams }: { teams: Team[] }) {
  if (teams.length === 0) return <p>There are no teams yet.</p>;

  return (
    <div className="flex flex-col gap-10">
      {byGroup(teams).map(({ group, heading, teams: inGroup }) => (
        <section key={group} className="flex flex-col gap-4">
          {heading && <SectionTitle as="h2">{heading}</SectionTitle>}
          <ul className="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
            {inGroup.map((team, index) => (
              // A grid item is as wide as its longest word unless told otherwise
              <li key={index} className="min-w-0">
                <TeamPanel team={team} level={heading ? "h3" : "h2"} />
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

function TeamPanel({ team, level }: { team: Team; level: "h2" | "h3" }) {
  return (
    <Panel>
      <SectionTitle as={level}>{team.name}</SectionTitle>
      {team.coaches.length === 0 ? (
        <p className="text-muted">No coach listed</p>
      ) : (
        <ul aria-label="Coaches" className="flex flex-col gap-1">
          {team.coaches.map((coach, index) => (
            <li key={index} className="break-words">
              {coach.name} <span className="text-sm text-muted">{coach.role}</span>
            </li>
          ))}
        </ul>
      )}
      <div className="border-t border-border pt-4">
        {team.practices.length === 0 ? (
          <p className="text-muted">No practice times listed</p>
        ) : (
          <RowList>
            {team.practices.map((practice, index) => (
              <PracticeRow key={index} practice={practice} />
            ))}
          </RowList>
        )}
      </div>
    </Panel>
  );
}

function PracticeRow({ practice }: { practice: Practice }) {
  const { weekday, starts_at, ends_at, venue, note } = practice;
  return (
    <Row
      lead={
        <>
          <span className="text-lg font-semibold">{starts_at}</span>
          <span className="text-sm">
            <span className="sr-only">to </span>
            {ends_at}
          </span>
        </>
      }
      title={weekday.charAt(0).toUpperCase() + weekday.slice(1)}
    >
      {/* The hall as ordinary text, so that a long note does not read as more of it */}
      {venue && <p className="text-text">{venue}</p>}
      {note && <p className="mt-1">{note}</p>}
    </Row>
  );
}
