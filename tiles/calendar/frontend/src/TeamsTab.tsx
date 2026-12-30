import type { Client } from "@skali/client";
import {
  Badge,
  ColourDot,
  FormField,
  Message,
  Note,
  Panel,
  SectionTitle,
  Select,
  teamColours,
  type TeamColour,
} from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { TeamsFirst, useTeamsSettingsOpen } from "./TeamsFirst";
import { calendarTexts } from "./texts";

/** A team of the calendar, as `GET /admin/teams` gives it. */
interface CalendarTeam {
  name: string;
  /** The team it is paired with, null when it is unpaired. */
  team_id: number | null;
  /** An admin chose the pair. */
  by_hand: boolean;
  /** The team its name alone pairs it with. */
  name_match: number | null;
  /** None when it is unpaired. */
  coaches: string[];
  colour?: TeamColour;
}

/** A team of the `teams` module. */
interface RosterTeam {
  id: number;
  name: string;
  group: string;
}

export interface Pairs {
  teams: CalendarTeam[];
  roster: RosterTeam[];
}

/** What the dropdown holds: a team's id, `none` for "No team", or empty for by name. */
type Pair = (team: string, value: string) => Promise<void>;

type Recolour = (team: string, colour: number) => Promise<void>;

/** The value of "No team" in the dropdown. */
const noTeam = "none";

/** The body of `PUT /admin/teams/pair` for what the dropdown of `team` holds. */
export function pairBody(team: string, value: string) {
  if (value === noTeam) return { team, team_id: null, unpaired: true };
  return { team, team_id: value === "" ? null : Number(value) };
}

/** What the dropdown of a calendar team holds. */
function chosenValue({ by_hand, team_id }: CalendarTeam): string | number {
  if (!by_hand) return "";
  return team_id ?? noTeam;
}

/** The Teams tab: which team each team of the calendar is. */
export function TeamsTab({ client, moduleId }: { client: Client; moduleId: string }) {
  const [pairs, setPairs] = useState<Pairs | null>(null);
  const [failed, setFailed] = useState(false);
  const teamsOpen = useTeamsSettingsOpen(client);

  const load = useCallback(
    () =>
      client.readModule<Pairs>(moduleId, "/admin/teams").then(
        (read) => {
          setPairs(read);
          setFailed(false);
        },
        () => setFailed(true),
      ),
    [client, moduleId],
  );

  useEffect(() => void load(), [load]);

  return (
    <div className="flex max-w-2xl flex-col gap-4">
      {failed && <Message>{calendarTexts.calendarTeamsUnread}</Message>}
      {pairs && (
        <CalendarTeamList
          pairs={pairs}
          teamsOpen={teamsOpen}
          pair={async (team, value) => {
            await client.writeModule(moduleId, "PUT", "/admin/teams/pair", pairBody(team, value));
            await load();
          }}
          recolour={async (team, colour) => {
            await client.writeModule(moduleId, "PUT", "/admin/teams/colour", { team, colour });
            await load();
          }}
        />
      )}
    </div>
  );
}

interface CalendarTeamListProps {
  pairs: Pairs;
  pair: Pair;
  recolour: Recolour;
  /** Whether the person may open the teams settings, to be linked to them. */
  teamsOpen: boolean;
}

/** The calendar's teams, each with the team it is paired with and its colour. */
export function CalendarTeamList({ pairs, pair, recolour, teamsOpen }: CalendarTeamListProps) {
  // What was last saved, and what could not be, as they are said
  const [saved, setSaved] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const { teams, roster } = pairs;
  const labelled = ({ name, group }: RosterTeam) => (group ? `${name} (${group})` : name);
  const byName = (id: number | null) => {
    const match = roster.find((team) => team.id === id);
    return match ? calendarTexts.pairByName(labelled(match)) : calendarTexts.pairByNameNone;
  };

  async function write(change: Promise<void>, done: string, undone: string) {
    setSaved(null);
    setFailed(null);
    try {
      await change;
      setSaved(done);
    } catch {
      setFailed(undone);
    }
  }

  return (
    <Panel>
      <SectionTitle as="h2">{calendarTexts.calendarTeamsTitle}</SectionTitle>
      <p className="text-muted">{calendarTexts.calendarTeamsHint}</p>
      {roster.length === 0 && (
        <Note tone="error">
          <TeamsFirst teamsOpen={teamsOpen} />
        </Note>
      )}
      {teams.length === 0 && <p>{calendarTexts.noCalendarTeams}</p>}
      {teams.length > 0 && (
        <ul className="flex flex-col divide-y divide-border">
          {teams.map((team) => (
            <li
              key={team.name}
              className="flex flex-wrap items-end justify-between gap-3 py-3.5 first:pt-0 last:pb-0"
            >
              <div className="flex min-w-0 flex-col items-start gap-1">
                <p className="flex gap-1.5 font-[650] wrap-anywhere">
                  {team.colour && (
                    <span className="flex h-lh shrink-0 items-center">
                      <ColourDot colour={team.colour} />
                    </span>
                  )}
                  <span className="min-w-0">{team.name}</span>
                </p>
                {team.team_id === null && <Badge tone="danger">{calendarTexts.unpaired}</Badge>}
                {team.coaches.length > 0 && (
                  <p className="text-detail wrap-anywhere text-muted">
                    {calendarTexts.pairedCoaches(team.coaches.join(", "))}
                  </p>
                )}
              </div>
              <div className="flex flex-wrap items-end gap-3">
                <FormField label={calendarTexts.teamFor(team.name)}>
                  <Select
                    value={chosenValue(team)}
                    disabled={roster.length === 0}
                    onChange={(event) =>
                      write(
                        pair(team.name, event.target.value),
                        calendarTexts.pairSaved(team.name),
                        calendarTexts.pairNotSaved,
                      )
                    }
                  >
                    <option value="">{byName(team.name_match)}</option>
                    <option value={noTeam}>{calendarTexts.noTeam}</option>
                    {roster.map((other) => (
                      <option key={other.id} value={other.id}>
                        {labelled(other)}
                      </option>
                    ))}
                  </Select>
                </FormField>
                <FormField label={calendarTexts.colourFor(team.name)}>
                  <Select
                    value={team.colour ?? ""}
                    onChange={(event) =>
                      write(
                        recolour(team.name, Number(event.target.value)),
                        calendarTexts.colourSaved(team.name),
                        calendarTexts.colourNotSaved,
                      )
                    }
                  >
                    {teamColours.map((colour) => (
                      <option key={colour} value={colour}>
                        {calendarTexts.colourName(colour)}
                      </option>
                    ))}
                  </Select>
                </FormField>
              </div>
            </li>
          ))}
        </ul>
      )}
      {/* There from the start, so that a screen reader hears it fill */}
      <p role="status">{saved}</p>
      {failed && <Message>{failed}</Message>}
    </Panel>
  );
}
