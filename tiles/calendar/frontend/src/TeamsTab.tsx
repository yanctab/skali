import type { Client } from "@skali/client";
import {
  Badge,
  ColourDot,
  FormField,
  Hint,
  Message,
  Note,
  Panel,
  SectionTitle,
  Select,
  teamColours,
  type TeamColour,
} from "@skali/kit";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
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

/** What is done in a list of the tab: a key, a pointer, another choice, or leaving it. */
export type Choice =
  | { type: "key"; key: string; altKey: boolean }
  | { type: "pointer" }
  | { type: "change"; value: string }
  | { type: "leave" };

/** A list that keys move through: what it shows, not yet saved. */
type Moved = { value: string | null; moving: boolean } | null;

/** Whether the key changes a closed list at once, as typing a name also does. */
function movesList(key: string): boolean {
  switch (key) {
    case "ArrowUp":
    case "ArrowDown":
    case "ArrowLeft":
    case "ArrowRight":
    case "PageUp":
    case "PageDown":
    case "Home":
    case "End":
      return true;
    default:
      return key.length === 1;
  }
}

/**
 * What a list holding `stored` shows and saves after `choice`. Keys that move
 * through it save nothing until Enter or leaving it: each entry passed is no
 * choice. What is picked with a pointer, or in the opened list, is one.
 */
export function choose(
  moved: Moved,
  stored: string,
  choice: Choice,
): { moved: Moved; save?: string } {
  const value = moved?.value ?? null;
  const save = value !== null && value !== stored ? value : undefined;
  if (choice.type === "leave") return { moved: null, save };
  if (choice.type === "pointer") return { moved: { value, moving: false } };
  if (choice.type === "change") {
    return moved?.moving
      ? { moved: { value: choice.value, moving: true } }
      : { moved: null, save: choice.value };
  }
  const { key, altKey } = choice;
  if (key === "Enter") return { moved: null, save };
  if (key === "Escape") return { moved: null };
  // These open the list, where a change is a choice
  if (key === " " || altKey) return { moved: { value, moving: false } };
  return { moved: movesList(key) ? { value, moving: true } : moved };
}

interface ChoiceSelectProps {
  stored: string;
  disabled?: boolean;
  onSave: (value: string) => void;
  children: ReactNode;
}

/** A list that saves only on a real choice. */
function ChoiceSelect({ stored, disabled, onSave, children }: ChoiceSelectProps) {
  // A ref too: a key and its change come before the list is drawn again
  const moved = useRef<Moved>(null);
  const [shown, setShown] = useState<string | null>(null);

  function take(choice: Choice) {
    const next = choose(moved.current, stored, choice);
    moved.current = next.moved;
    setShown(next.moved?.value ?? null);
    if (next.save !== undefined) onSave(next.save);
  }

  return (
    <Select
      value={shown ?? stored}
      disabled={disabled}
      onKeyDown={({ key, altKey }) => take({ type: "key", key, altKey })}
      onPointerDown={() => take({ type: "pointer" })}
      onChange={(event) => take({ type: "change", value: event.target.value })}
      onBlur={() => take({ type: "leave" })}
    >
      {children}
    </Select>
  );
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

  /** The other calendar teams that are the same team, which may be so. */
  const sharing = ({ name, team_id }: CalendarTeam) =>
    teams
      .filter((other) => team_id !== null && other.team_id === team_id && other.name !== name)
      .map((other) => other.name)
      .join(", ");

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
              className="flex flex-col items-start gap-3 py-3.5 first:pt-0 last:pb-0"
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
                {sharing(team) && <Hint>{calendarTexts.sharedPair(sharing(team))}</Hint>}
              </div>
              <div className="flex w-full flex-wrap items-end gap-3">
                {/* One width, whatever the longest name in the list */}
                <div className="w-full sm:w-88">
                  <FormField label={calendarTexts.teamFor(team.name)}>
                    <ChoiceSelect
                      stored={String(chosenValue(team))}
                      disabled={roster.length === 0}
                      onSave={(value) =>
                        write(
                          pair(team.name, value),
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
                    </ChoiceSelect>
                  </FormField>
                </div>
                {/* One width, whatever the name of the colour */}
                <div className="w-full sm:w-40">
                  <FormField label={calendarTexts.colourFor(team.name)}>
                    <ChoiceSelect
                      stored={String(team.colour ?? "")}
                      onSave={(value) =>
                        write(
                          recolour(team.name, Number(value)),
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
                    </ChoiceSelect>
                  </FormField>
                </div>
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
