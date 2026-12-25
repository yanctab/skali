import { Message, PageLayout, Tabs, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { SourceForm, type Source } from "./SourceForm";
import { SyncStatus } from "./SyncStatus";
import { TeamsTab } from "./TeamsTab";

interface Answer {
  /** Null until the first save. */
  source: Source | null;
  defaults: Source;
}

export function AdminPage({ client, moduleId }: TilePageProps) {
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [failed, setFailed] = useState(false);
  // Counted up when a sync has ended, which may have changed the teams
  const [syncs, setSyncs] = useState(0);
  const synced = useCallback(() => setSyncs((count) => count + 1), []);

  const read = useCallback(
    () => client.readModule<Answer>(moduleId, "/admin/source"),
    [client, moduleId],
  );

  useEffect(() => {
    read().then(setAnswer, () => setFailed(true));
  }, [read]);

  /** Saves the source and gives it as saved: the server tidies it. */
  async function save(values: Source): Promise<Source> {
    await client.writeModule(moduleId, "PUT", "/admin/source", values);
    const saved = await read();
    // Sync now is off until a source is saved
    setAnswer(saved);
    return saved.source!;
  }

  return (
    <PageLayout title="Teams settings">
      <div className="flex flex-col gap-4">
        {failed && <Message>The settings could not be loaded. Reload the page.</Message>}
        <Tabs
          label="Teams settings"
          tabs={[
            {
              id: "teams",
              label: "Teams",
              content: <TeamsTab client={client} moduleId={moduleId} refresh={syncs} />,
            },
            {
              id: "svenskalag",
              label: "Svenskalag",
              content: answer && (
                <div className="flex max-w-2xl flex-col gap-4">
                  <SyncStatus
                    client={client}
                    moduleId={moduleId}
                    hasSource={answer.source !== null}
                    onSynced={synced}
                  />
                  <SourceForm source={answer.source ?? answer.defaults} save={save} />
                </div>
              ),
            },
          ]}
        />
      </div>
    </PageLayout>
  );
}
