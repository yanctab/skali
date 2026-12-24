import { ApiError, type Client } from "@skali/client";
import { Badge, Button, Message, Panel, SectionTitle } from "@skali/kit";
import { useEffect, useState } from "react";

/** A page of the library, as `GET /admin/pages` has it. */
export interface Listed {
  id: number;
  title: string;
  section: string;
  url: string;
  fetched: string;
  changed: string;
  /** An admin uploaded it: `fetched` is when, and `url` may be empty. */
  uploaded: boolean;
  status: "current" | "stale";
}

/** One page, with its text. */
interface Page extends Listed {
  markdown: string;
}

const statuses = {
  current: { word: "Up to date", tone: "secondary" },
  stale: { word: "Stale", tone: "accent" },
} as const;

export const dayMonth = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });
const full = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});
export const at = (time: string) => full.format(new Date(time));

export function Source({ url }: { url: string }) {
  return (
    <a href={url} target="_blank" rel="noreferrer" className="break-all">
      {url}
    </a>
  );
}

export function Status({ page }: { page: Listed }) {
  const { word, tone } = statuses[page.status];
  return <Badge tone={tone}>{word}</Badge>;
}

/**
 * Where a page is from. An uploaded document has a source only if it is
 * published at an address, and is never out of date.
 */
export function Facts({ page }: { page: Listed }) {
  return (
    <dl className="flex flex-col gap-3">
      {page.url && (
        <div>
          <dt className="text-sm text-muted">Source</dt>
          <dd>
            <Source url={page.url} />
          </dd>
        </div>
      )}
      <div>
        <dt className="text-sm text-muted">Section</dt>
        <dd>{page.section || "No section"}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted">{page.uploaded ? "Uploaded" : "Fetched"}</dt>
        <dd>{at(page.fetched)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted">Changed</dt>
        <dd>{at(page.changed)}</dd>
      </div>
      {!page.uploaded && (
        <div>
          <dt className="text-sm text-muted">Status</dt>
          <dd>
            <Status page={page} />
          </dd>
        </div>
      )}
    </dl>
  );
}

interface ReaderProps {
  client: Client;
  moduleId: string;
  /** Where the module has the page: the admin and the search each have a route. */
  path: string;
  /** Names what closing leads back to. */
  back: string;
  close: () => void;
}

/** One page: its text as the library holds it, beside where it is from. */
export function Reader({ client, moduleId, path, back, close }: ReaderProps) {
  const [page, setPage] = useState<Page | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    client
      .readModule<Page>(moduleId, path)
      .then(setPage, (error) =>
        setMessage(
          error instanceof ApiError && error.reason === "no_page"
            ? "The page is no longer in the library."
            : "The page could not be loaded. Go back and open it again.",
        ),
      );
  }, [client, moduleId, path]);

  return (
    <div className="flex max-w-5xl flex-col items-start gap-4">
      <Button variant="quiet" autoFocus onClick={close}>
        {back}
      </Button>
      {message && <Message>{message}</Message>}
      {page && (
        <div className="grid w-full items-start gap-4 lg:grid-cols-[minmax(0,1fr)_18rem]">
          {/* First where there is one column, so that the source is seen before the text */}
          <div className="min-w-0 lg:order-last">
            <Panel>
              <Facts page={page} />
            </Panel>
          </div>
          <div className="min-w-0">
            <Panel>
              <SectionTitle>{page.title || "Untitled"}</SectionTitle>
              <p className="text-sm text-muted">The text as an LLM gets it, in Markdown.</p>
              <pre className="max-w-[80ch] font-body whitespace-pre-wrap break-words">
                {page.markdown}
              </pre>
            </Panel>
          </div>
        </div>
      )}
    </div>
  );
}
