import { Message, PageLayout, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { LeadTeams } from "./LeadTeams";
import { SourceForm, type Source } from "./SourceForm";
import { SyncStatus } from "./SyncStatus";
import { TeamsTab, type AdminTeam } from "./TeamsTab";
import { teamsTexts } from "./texts";

interface Answer {
  /** Null until the first save. */
  source: Source | null;
  defaults: Source;
  /** How many teams another website's list would delist. */
  crawled_teams: number;
}

export function AdminPage({ client, moduleId }: TilePageProps) {
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [failed, setFailed] = useState(false);
  // Every tab shows or changes the teams
  const [teams, setTeams] = useState<AdminTeam[] | null>(null);
  const [teamsFailed, setTeamsFailed] = useState(false);
  const loadTeams = useCallback(
    () =>
      client.readModule<{ teams: AdminTeam[] }>(moduleId, "/admin/teams").then(
        (answer) => {
          setTeams(answer.teams);
          setTeamsFailed(false);
        },
        () => setTeamsFailed(true),
      ),
    [client, moduleId],
  );

  useEffect(() => void loadTeams(), [loadTeams]);

  const read = useCallback(
    () => client.readModule<Answer>(moduleId, "/admin/source"),
    [client, moduleId],
  );

  useEffect(() => {
    read().then(setAnswer, () => setFailed(true));
  }, [read]);

  /** Saves the source and gives it as saved: the server tidies it. */
  async function save(values: Source, confirmed: boolean): Promise<Source> {
    await client.writeModule(moduleId, "PUT", "/admin/source", { ...values, confirmed });
    const saved = await read();
    // Sync now is off until a source is saved
    setAnswer(saved);
    return saved.source!;
  }

  return (
    <PageLayout
      title={teamsTexts.settingsTitle}
      lead={teamsTexts.settingsLead}
      tabs={{
        label: teamsTexts.settingsTitle,
        tabs: [
          {
            id: "teams",
            label: teamsTexts.title,
            content: (
              <TeamsTab
                client={client}
                moduleId={moduleId}
                teams={teams}
                failed={teamsFailed}
                reload={loadTeams}
              />
            ),
          },
          {
            id: "lead",
            label: teamsTexts.leadTeams,
            content: (
              <LeadTeams
                client={client}
                moduleId={moduleId}
                teams={teams}
                failed={teamsFailed}
                reload={loadTeams}
              />
            ),
          },
          {
            id: "svenskalag",
            label: teamsTexts.svenskalag,
            // Here and not above the tabs, where the band is
            content: failed ? (
              <Message>{teamsTexts.settingsLoadFailed}</Message>
            ) : (
              answer && (
                <div className="flex max-w-2xl flex-col gap-4">
                  <SyncStatus
                    client={client}
                    moduleId={moduleId}
                    hasSource={answer.source !== null}
                    teams={teams}
                    reload={loadTeams}
                  />
                  <SourceForm
                    source={answer.source ?? answer.defaults}
                    save={save}
                    crawledTeams={() => read().then((answer) => answer.crawled_teams)}
                  />
                </div>
              )
            ),
          },
        ],
      }}
    />
  );
}
