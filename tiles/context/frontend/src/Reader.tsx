import { ApiError, type Client } from "@skali/client";
import { Badge, Button, FileText, Hint, Message, Panel, PlainText, SectionTitle } from "@skali/kit";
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
          <dt>
            <Hint as="span">Source</Hint>
          </dt>
          <dd>
            <Source url={page.url} />
          </dd>
        </div>
      )}
      <div>
        <dt>
          <Hint as="span">Section</Hint>
        </dt>
        <dd>{page.section || "No section"}</dd>
      </div>
      <div>
        <dt>
          <Hint as="span">{page.uploaded ? "Uploaded" : "Fetched"}</Hint>
        </dt>
        <dd>{at(page.fetched)}</dd>
      </div>
      <div>
        <dt>
          <Hint as="span">Changed</Hint>
        </dt>
        <dd>{at(page.changed)}</dd>
      </div>
      {!page.uploaded && (
        <div>
          <dt>
            <Hint as="span">Status</Hint>
          </dt>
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

  // The way back and where the page is from are one panel, there before the page
  // is read, at the left and, where there is one column, first
  return (
    <div className="grid max-w-5xl items-start gap-4 lg:grid-cols-[18rem_minmax(0,1fr)]">
      <div className="min-w-0">
        <Panel>
          <div>
            <Button variant="quiet" autoFocus onClick={close}>
              {back}
            </Button>
          </div>
          {message && <Message>{message}</Message>}
          {page && <Facts page={page} />}
        </Panel>
      </div>
      {page && (
        <div className="min-w-0">
          <Panel>
            <SectionTitle icon={<FileText size={20} />}>{page.title || "Untitled"}</SectionTitle>
            <Hint>The text as an LLM gets it, in Markdown.</Hint>
            <PlainText>{page.markdown}</PlainText>
          </Panel>
        </div>
      )}
    </div>
  );
}
