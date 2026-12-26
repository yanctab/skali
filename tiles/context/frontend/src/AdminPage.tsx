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
      () => setMessage("The source could not be loaded. Reload the page."),
    );
  }, [read]);

  function setUp() {
    setMessage(null);
    setDeleted(false);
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
          <SectionTitle icon={<Globe size={20} />}>Website</SectionTitle>
          {message && <Message>{message}</Message>}
          <p>
            No website is set up. Setting up starts from the usual sections and excludes of a
            Svenskalag site; you add its address.
          </p>
          <div>
            {/* The button that deleted is gone, so the focus comes here */}
            <Button autoFocus={deleted} onClick={setUp}>
              Set up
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
        {deleted && "The source and its pages are deleted."}
      </p>
    </div>
  );

  return (
    <PageLayout
      title="Context settings"
      lead="What the library holds, for people and their LLMs to read."
      tabs={{
        label: "Source, pages and documents",
        tabs: [
          { id: "svenskalag", label: "Svenskalag", content: svenskalag },
          {
            id: "pages",
            label: "Pages",
            content: <PagesTab key={removals} client={client} moduleId={moduleId} />,
          },
          {
            id: "documents",
            label: "Documents",
            content: <DocumentsTab client={client} moduleId={moduleId} />,
          },
        ],
      }}
    />
  );
}
