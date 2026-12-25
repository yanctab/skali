import { Message, PageLayout, Tabs, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { SourceForm, type Source } from "./SourceForm";

interface Answer {
  /** Null until the first save. */
  source: Source | null;
  defaults: Source;
}

export function AdminPage({ client, moduleId }: TilePageProps) {
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [failed, setFailed] = useState(false);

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
    return (await read()).source!;
  }

  return (
    <PageLayout title="Teams settings">
      <div className="flex flex-col gap-4">
        {failed && <Message>The settings could not be loaded. Reload the page.</Message>}
        <Tabs
          label="Teams settings"
          tabs={[
            {
              id: "svenskalag",
              label: "Svenskalag",
              content: answer && (
                <div className="max-w-2xl">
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
