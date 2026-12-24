import { Button, Message, PageLayout, Panel, Tabs, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { CrawlStatus } from "./CrawlStatus";
import { PagesTab } from "./PagesTab";
import { SourceForm, type Source } from "./SourceForm";

export function AdminPage({ client, moduleId }: TilePageProps) {
  // Undefined while loading, null when no source is set up
  const [source, setSource] = useState<Source | null | undefined>(undefined);
  // What a setup starts from, once the admin has begun one
  const [defaults, setDefaults] = useState<Source | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  const read = useCallback(
    () => client.readModule<{ source: Source | null }>(moduleId, "/admin/source"),
    [client, moduleId],
  );

  useEffect(() => {
    read().then(
      (answer) => setSource(answer.source),
      () => setMessage("The source could not be loaded. Reload the page."),
    );
  }, [read]);

  function setUp() {
    setMessage(null);
    client
      .readModule<Source>(moduleId, "/admin/source/defaults")
      .then(setDefaults, () => setMessage("The setup could not be started. Try again."));
  }

  /** Stores the source and gives it as stored: the server tidies it. */
  async function save(values: Source): Promise<Source> {
    await client.writeModule(moduleId, "PUT", "/admin/source", values);
    const stored = (await read()).source!;
    setSource(stored);
    return stored;
  }

  const shown = source ?? defaults;
  const svenskalag = (
    <div className="flex max-w-2xl flex-col gap-4">
      {source === null && !defaults && (
        <Panel>
          <p>
            No website is set up. Setting up starts from the usual sections and excludes of a
            Svenskalag site; you add its address.
          </p>
          <div>
            <Button onClick={setUp}>Set up</Button>
          </div>
        </Panel>
      )}
      {source && <CrawlStatus client={client} moduleId={moduleId} />}
      {shown && <SourceForm source={shown} save={save} />}
    </div>
  );

  return (
    <PageLayout title="Context settings">
      <div className="flex flex-col gap-4">
        {message && <Message>{message}</Message>}
        <Tabs
          label="Source and pages"
          tabs={[
            { id: "svenskalag", label: "Svenskalag", content: svenskalag },
            {
              id: "pages",
              label: "Pages",
              content: <PagesTab client={client} moduleId={moduleId} />,
            },
          ]}
        />
      </div>
    </PageLayout>
  );
}
