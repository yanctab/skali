import type { Client } from "@skali/client";
import {
  Button,
  Checkbox,
  Hint,
  Message,
  Panel,
  PersonSelect,
  SectionTitle,
  UserPlus,
} from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { byGroup } from "./TeamsPage";
import { Said, type AdminTeam } from "./TeamsTab";
import { teamsTexts } from "./texts";
import { people, type User, type UserList } from "./UserForm";

/** The ids of the active teams where the user is a coach. */
export const ledBy = (teams: AdminTeam[], user: number) =>
  teams
    .filter((team) => team.status === "active")
    .filter((team) => team.coaches.some((coach) => coach.user?.id === user))
    .map((team) => team.id);

interface LedTeamsProps {
  user: User;
  teams: AdminTeam[];
  onSave: (teams: number[]) => Promise<unknown>;
}

/** A box for each active team, ticked where the user leads it. */
export function LedTeams({ user, teams, onSave }: LedTeamsProps) {
  const [ticked, setTicked] = useState(() => ledBy(teams, user.id));
  const [saving, setSaving] = useState(false);
  const active = teams.filter((team) => team.status === "active");

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    await onSave(ticked);
    setSaving(false);
  }

  if (active.length === 0) return <p>{teamsTexts.noTeamsToLead}</p>;
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <SectionTitle as="h3">{teamsTexts.teamsOf(user.name)}</SectionTitle>
      <div className="max-w-prose">
        <Hint>{teamsTexts.untickHint}</Hint>
      </div>
      {byGroup(active).map(({ group, heading, teams: inGroup }) => (
        <fieldset key={group} className="min-w-0">
          {heading && <legend className="font-[650]">{heading}</legend>}
          <ul className="grid gap-x-8 sm:grid-cols-2 lg:grid-cols-3">
            {inGroup.map((team) => (
              <li key={team.id} className="min-w-0">
                <Checkbox
                  label={team.name}
                  checked={ticked.includes(team.id)}
                  onChange={(event) =>
                    setTicked((before) =>
                      event.target.checked
                        ? [...before, team.id]
                        : before.filter((id) => id !== team.id),
                    )
                  }
                />
              </li>
            ))}
          </ul>
        </fieldset>
      ))}
      <div>
        <Button type="submit" aria-disabled={saving}>
          {teamsTexts.saveTeams}
        </Button>
      </div>
    </form>
  );
}

interface LeadTeamsProps {
  client: Client;
  moduleId: string;
  /** Every team; null until they are read. */
  teams: AdminTeam[] | null;
  /** The last read of them did not work. */
  failed: boolean;
  /** Reads them again. */
  reload: () => Promise<void>;
}

/** An admin picks a user and ticks the teams they lead. */
export function LeadTeams({ client, moduleId, teams, failed, reload }: LeadTeamsProps) {
  const [users, setUsers] = useState<User[] | null>(null);
  const [usersFailed, setUsersFailed] = useState(false);
  const [chosen, setChosen] = useState<{ value: string; picked: number | null }>({
    value: "",
    picked: null,
  });
  const [said, setSaid] = useState<string | null>(null);
  const [refused, setRefused] = useState<string | null>(null);

  useEffect(() => {
    client.readModule<UserList>(moduleId, "/admin/users").then(
      (read) => setUsers(read.users),
      () => setUsersFailed(true),
    );
  }, [client, moduleId]);

  const user = users?.find((one) => one.id === chosen.picked);

  async function save(to: User, led: number[]) {
    setSaid(null);
    setRefused(null);
    try {
      await client.writeModule(moduleId, "PUT", `/admin/users/${to.id}/teams`, { teams: led });
      setSaid(teamsTexts.teamsOfSaved(to.name));
    } catch {
      setRefused(teamsTexts.teamsOfUnsure(to.name));
    }
    await reload();
  }

  return (
    <div className="flex flex-col gap-4">
      <Panel>
        <SectionTitle as="h2" icon={<UserPlus size={20} />}>
          {teamsTexts.leadTeams}
        </SectionTitle>
        {failed && <Message>{teamsTexts.loadFailed}</Message>}
        {usersFailed && <Message>{teamsTexts.usersLoadFailed}</Message>}
        <p className="max-w-prose text-muted">{teamsTexts.leadHint}</p>
        <PersonSelect
          label={teamsTexts.user}
          people={people(users ?? [])}
          value={chosen.value}
          picked={chosen.picked}
          onChange={(value, picked) => {
            setChosen({ value, picked });
            setSaid(null);
            setRefused(null);
          }}
        />
        {user && teams && (
          // Made anew for another user, with that user's ticks
          <LedTeams key={user.id} user={user} teams={teams} onSave={(led) => save(user, led)} />
        )}
      </Panel>
      <Said said={said} refused={refused} />
    </div>
  );
}
