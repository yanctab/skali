import { Button, FormField, Hint, Message, Select, Summary, TextInput } from "@skali/kit";
import { useId, useState, type FormEvent } from "react";
import type { OwnLink } from "./query";
import { calendarTexts } from "./texts";

const same = (one: OwnLink, other: OwnLink) =>
  one.team === other.team && one.coach.toLowerCase() === other.coach.toLowerCase();

/**
 * The links with this one added, or as they are when it is among them; null
 * while the name or the team is missing.
 */
export function addLink(links: OwnLink[], coach: string, team: string): OwnLink[] | null {
  const link = { coach: coach.trim(), team };
  if (!link.coach || !team) return null;
  return links.some((other) => same(other, link)) ? links : [...links, link];
}

interface OwnLinksProps {
  /** The names offered; a new one can be written. None for a visitor. */
  coaches: string[];
  teams: string[];
  links: OwnLink[];
  /** Set when the last change could not be saved. */
  unsaved?: boolean;
  onChange: (links: OwnLink[]) => void;
}

/**
 * The reader's own links, "I also play in this team": closed until asked for,
 * with how many there are in its heading.
 */
export function OwnLinks({ coaches, teams, links, unsaved, onChange }: OwnLinksProps) {
  const [coach, setCoach] = useState("");
  const [team, setTeam] = useState("");
  // Set once a link was asked for without all of it
  const [asked, setAsked] = useState(false);
  const known = useId();

  function add(event: FormEvent) {
    event.preventDefault();
    const added = addLink(links, coach, team);
    setAsked(!added);
    if (!added) return;
    onChange(added);
    // The name is kept: one is often in more than one team
    setTeam("");
  }

  return (
    <>
      {/* Outside the section, which may be closed */}
      {unsaved && <Message>{calendarTexts.linksUnsaved}</Message>}
      <details>
        <Summary>{calendarTexts.ownLinks(links.length)}</Summary>
        <div className="flex flex-col gap-3 pt-3">
          <Hint>{calendarTexts.ownLinksHint}</Hint>
          {links.length > 0 && (
            <ul className="flex flex-col gap-1">
              {links.map((link) => {
                const words = calendarTexts.playsIn(link.coach, link.team);
                return (
                  <li key={words} className="flex flex-wrap items-center gap-3">
                    {words}
                    <Button
                      variant="quiet"
                      size="sm"
                      onClick={() => onChange(links.filter((other) => other !== link))}
                    >
                      {calendarTexts.removeLink}
                      <span className="sr-only"> {words}</span>
                    </Button>
                  </li>
                );
              })}
            </ul>
          )}
          <form noValidate onSubmit={add} className="flex flex-wrap items-start gap-3">
            <FormField
              label={calendarTexts.coachName}
              error={asked && !coach.trim() ? calendarTexts.coachNameMissing : undefined}
            >
              <TextInput list={known} value={coach} onChange={(e) => setCoach(e.target.value)} />
            </FormField>
            <datalist id={known}>
              {coaches.map((name) => (
                <option key={name} value={name} />
              ))}
            </datalist>
            <FormField
              label={calendarTexts.team}
              error={asked && !team ? calendarTexts.teamMissing : undefined}
            >
              <Select value={team} onChange={(e) => setTeam(e.target.value)}>
                <option value="">{calendarTexts.pickTeam}</option>
                {teams.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </Select>
            </FormField>
            {/* Level with the boxes, under their labels */}
            <div className="sm:pt-7">
              <Button type="submit" variant="secondary">
                {calendarTexts.addTeamLink}
              </Button>
            </div>
          </form>
        </div>
      </details>
    </>
  );
}
