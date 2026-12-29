import {
  Button,
  Globe,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  type TilePageProps,
} from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { CrawlStatus } from "./CrawlStatus";
import { DeleteSource } from "./DeleteSource";
import { DocumentsTab } from "./DocumentsTab";
import { PagesTab } from "./PagesTab";
import { SourceForm, type Source } from "./SourceForm";
import { contextTexts } from "./texts";

export function AdminPage({ client, moduleId }: TilePageProps) {
  // Undefined while loading, null when no source is set up
  const [source, setSource] = useState<Source | null | undefined>(undefined);
  // What a setup starts from, once the admin has begun one
  const [defaults, setDefaults] = useState<Source | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  // The source was deleted on this visit, and no setup has been begun since
  const [deleted, setDeleted] = useState(false);
  // How often a source has gone: the Pages tab then starts over, with nothing read
  const [removals, setRemovals] = useState(0);

  const read = useCallback(
    () => client.readModule<{ source: Source | null }>(moduleId, "/admin/source"),
    [client, moduleId],
  );

  useEffect(() => {
    read().then(
      (answer) => setSource(answer.source),
      () => setMessage(contextTexts.sourceLoadFailed),
    );
  }, [read]);

  function setUp() {
    setMessage(null);
    setDeleted(false);
    client
      .readModule<Source>(moduleId, "/admin/source/defaults")
      .then(setDefaults, () => setMessage(contextTexts.setUpFailed));
  }

  /** Stores the source and gives it as stored: the server tidies it. */
  async function save(values: Source): Promise<Source> {
    await client.writeModule(moduleId, "PUT", "/admin/source", values);
    const stored = (await read()).source!;
    setSource(stored);
    return stored;
  }

  async function countPages(): Promise<number | null> {
    const answer = await client.readModule<{ source: Source | null; page_count: number }>(
      moduleId,
      "/admin/source",
    );
    return answer.source && answer.page_count;
  }

  function gone() {
    setSource(null);
    setDefaults(null);
    setDeleted(true);
    setRemovals((count) => count + 1);
  }

  const shown = source ?? defaults;
  const svenskalag = (
    <div className="flex max-w-2xl flex-col gap-4">
      {/* The source could not be read: there is no panel to say it in */}
      {source === undefined && message && <Message>{message}</Message>}
      {source === null && !defaults && (
        <Panel>
          <SectionTitle icon={<Globe size={20} />}>{contextTexts.website}</SectionTitle>
          {message && <Message>{message}</Message>}
          <p>{contextTexts.noWebsite}</p>
          <div>
            {/* The button that deleted is gone, so the focus comes here */}
            <Button autoFocus={deleted} onClick={setUp}>
              {contextTexts.setUp}
            </Button>
          </div>
        </Panel>
      )}
      {source && <CrawlStatus client={client} moduleId={moduleId} />}
      {shown && <SourceForm source={shown} save={save} />}
      {source && (
        <DeleteSource
          countPages={countPages}
          remove={() => client.writeModule(moduleId, "DELETE", "/admin/source")}
          onGone={gone}
        />
      )}
      {/* There from the start, so that a screen reader hears it fill */}
      <p role="status" className="empty:hidden">
        {deleted && contextTexts.sourceDeleted}
      </p>
    </div>
  );

  return (
    <PageLayout
      title={contextTexts.settingsTitle}
      lead={contextTexts.settingsLead}
      tabs={{
        label: contextTexts.settingsTabs,
        tabs: [
          { id: "svenskalag", label: contextTexts.svenskalagTab, content: svenskalag },
          {
            id: "pages",
            label: contextTexts.pagesTab,
            content: <PagesTab key={removals} client={client} moduleId={moduleId} />,
          },
          {
            id: "documents",
            label: contextTexts.documentsTab,
            content: <DocumentsTab client={client} moduleId={moduleId} />,
          },
        ],
      }}
    />
  );
}
