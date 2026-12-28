import {
  capitalised,
  compareNames,
  Hint,
  LeadNote,
  Message,
  PageLayout,
  Panel,
  Row,
  RowList,
  SectionTitle,
  type TilePageProps,
  Users,
} from "@skali/kit";
import { useEffect, useState } from "react";
import { dayName } from "./entries";
import { teamsTexts } from "./texts";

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
    <PageLayout title={teamsTexts.title} lead={teamsTexts.lead}>
      {failed && <Message>{teamsTexts.loadFailed}</Message>}
      {teams && <TeamList teams={teams} />}
    </PageLayout>
  );
}

/**
 * The teams by their group, the groups in the order they are given in and the
 * teams of each by name, each group with the heading it stands under, which
 * may be none.
 */
export function byGroup<T extends { group: string; name: string }>(teams: T[]) {
  const groups = new Map<string, T[]>();
  for (const team of teams) {
    const group = groups.get(team.group);
    if (group) group.push(team);
    else groups.set(team.group, [team]);
  }
  return [...groups].map(([group, inGroup]) => ({
    group,
    // Beside named groups, the rest would read as part of the one above
    heading: group || (groups.size > 1 ? teamsTexts.otherTeams : ""),
    teams: [...inGroup].sort((a, b) => compareNames(a.name, b.name)),
  }));
}

/** The teams under their group headings, the groups in the order they are given in. */
export function TeamList({ teams }: { teams: Team[] }) {
  if (teams.length === 0) {
    return (
      <Panel>
        <p>{teamsTexts.noTeams}</p>
      </Panel>
    );
  }

  return (
    <div className="flex flex-col gap-5">
      {byGroup(teams).map(({ group, heading, teams: inGroup }) => (
        <Panel key={group}>
          {heading && (
            <SectionTitle as="h2" icon={<Users size={20} />}>
              {heading}
            </SectionTitle>
          )}
          <ul className="grid gap-x-8 gap-y-8 md:grid-cols-2 lg:grid-cols-3">
            {inGroup.map((team, index) => (
              // A grid item is as wide as its longest word unless told otherwise
              <li key={index} className="min-w-0">
                <TeamBlock team={team} level={heading ? "h3" : "h2"} />
              </li>
            ))}
          </ul>
        </Panel>
      ))}
    </div>
  );
}

function TeamBlock({ team, level }: { team: Team; level: "h2" | "h3" }) {
  return (
    <div className="flex flex-col gap-4">
      <SectionTitle as={level}>{team.name}</SectionTitle>
      {team.coaches.length === 0 ? (
        <p className="text-muted">{teamsTexts.noCoach}</p>
      ) : (
        <ul aria-label={teamsTexts.coaches} className="flex flex-col gap-1">
          {team.coaches.map((coach, index) => (
            <li key={index} className="wrap-anywhere">
              {coach.name} <Hint as="span">{coach.role}</Hint>
            </li>
          ))}
        </ul>
      )}
      <div className="border-t border-border pt-4">
        {team.practices.length === 0 ? (
          <p className="text-muted">{teamsTexts.noPractices}</p>
        ) : (
          <RowList>
            {team.practices.map((practice, index) => (
              <PracticeRow key={index} practice={practice} />
            ))}
          </RowList>
        )}
      </div>
    </div>
  );
}

function PracticeRow({ practice }: { practice: Practice }) {
  const { weekday, starts_at, ends_at, venue, note } = practice;
  return (
    <Row
      lead={
        <>
          <span>{starts_at}</span>
          <LeadNote>
            <span className="sr-only">{teamsTexts.to} </span>
            {ends_at}
          </LeadNote>
        </>
      }
      title={capitalised(dayName(weekday))}
    >
      {/* The hall as ordinary text, so that a long note does not read as more of it */}
      {venue && <p className="text-text">{venue}</p>}
      {note && <p className="mt-1">{note}</p>}
    </Row>
  );
}
