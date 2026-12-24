import { ApiError, type Client } from "@skali/client";
import { Badge, Button, Message, Panel, Row, RowList, SectionTitle } from "@skali/kit";
import { useEffect, useState } from "react";

/** A page of the library, as `GET /admin/pages` has it. */
interface Listed {
  id: number;
  title: string;
  section: string;
  url: string;
  fetched: string;
  changed: string;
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

/** Between two reads of the list, so that what a crawl stores turns up. */
const AGAIN = 10_000;

const dayMonth = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });
const full = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});
const at = (time: string) => full.format(new Date(time));

function Source({ url }: { url: string }) {
  return (
    <a href={url} target="_blank" rel="noreferrer" className="break-all">
      {url}
    </a>
  );
}

function Status({ page }: { page: Listed }) {
  const { word, tone } = statuses[page.status];
  return <Badge tone={tone}>{word}</Badge>;
}

interface ListProps {
  pages: Listed[];
  /** The page read last, whose button gets the focus back. */
  last: number | null;
  open: (id: number) => void;
}

/** The pages by section, in the order the server gives them. */
function List({ pages, last, open }: ListProps) {
  const sections = [...new Set(pages.map((page) => page.section))];
  return (
    <div className="flex max-w-2xl flex-col gap-4">
      {sections.map((section) => (
        <Panel key={section}>
          <SectionTitle>{section || "No section"}</SectionTitle>
          <RowList>
            {pages
              .filter((page) => page.section === section)
              .map((page) => (
                <Row
                  key={page.id}
                  lead={
                    <>
                      <span className="text-sm text-muted">Changed</span>
                      <span className="font-semibold">
                        {dayMonth.format(new Date(page.changed))}
                      </span>
                      <span className="text-sm text-muted">
                        {new Date(page.changed).getFullYear()}
                      </span>
                    </>
                  }
                  title={page.title || "Untitled"}
                  marks={
                    <>
                      <Status page={page} />
                      <Button
                        variant="secondary"
                        size="sm"
                        autoFocus={page.id === last}
                        aria-label={`Open ${page.title || page.url}`}
                        onClick={() => open(page.id)}
                      >
                        Open
                      </Button>
                    </>
                  }
                >
                  <p>
                    <Source url={page.url} />
                  </p>
                  <p>Fetched {at(page.fetched)}</p>
                </Row>
              ))}
          </RowList>
        </Panel>
      ))}
    </div>
  );
}

interface ReaderProps {
  client: Client;
  moduleId: string;
  id: number;
  close: () => void;
}

/** One page: its text as the library holds it, beside where it is from. */
function Reader({ client, moduleId, id, close }: ReaderProps) {
  const [page, setPage] = useState<Page | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    client
      .readModule<Page>(moduleId, `/admin/pages/${id}`)
      .then(setPage, (error) =>
        setMessage(
          error instanceof ApiError && error.reason === "no_page"
            ? "The page is no longer in the library."
            : "The page could not be loaded. Go back and open it again.",
        ),
      );
  }, [client, moduleId, id]);

  return (
    <div className="flex max-w-5xl flex-col items-start gap-4">
      <Button variant="quiet" autoFocus onClick={close}>
        All pages
      </Button>
      {message && <Message>{message}</Message>}
      {page && (
        <div className="grid w-full items-start gap-4 lg:grid-cols-[minmax(0,1fr)_18rem]">
          {/* First where there is one column, so that the source is seen before the text */}
          <div className="min-w-0 lg:order-last">
            <Panel>
              <dl className="flex flex-col gap-3">
                <div>
                  <dt className="text-sm text-muted">Source</dt>
                  <dd>
                    <Source url={page.url} />
                  </dd>
                </div>
                <div>
                  <dt className="text-sm text-muted">Section</dt>
                  <dd>{page.section || "No section"}</dd>
                </div>
                <div>
                  <dt className="text-sm text-muted">Fetched</dt>
                  <dd>{at(page.fetched)}</dd>
                </div>
                <div>
                  <dt className="text-sm text-muted">Changed</dt>
                  <dd>{at(page.changed)}</dd>
                </div>
                <div>
                  <dt className="text-sm text-muted">Status</dt>
                  <dd>
                    <Status page={page} />
                  </dd>
                </div>
              </dl>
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

interface PagesTabProps {
  client: Client;
  moduleId: string;
}

/** Every page of the library, and one of them to read. */
export function PagesTab({ client, moduleId }: PagesTabProps) {
  const [pages, setPages] = useState<Listed[] | null>(null);
  const [unread, setUnread] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const [last, setLast] = useState<number | null>(null);

  useEffect(() => {
    // Not while a page is read; the list is read anew on the way back
    if (open !== null) return;
    let left = false;
    let next: ReturnType<typeof setTimeout> | undefined;
    async function poll() {
      try {
        const answer = await client.readModule<{ pages: Listed[] }>(moduleId, "/admin/pages");
        if (left) return;
        setPages(answer.pages);
        setUnread(false);
      } catch {
        if (left) return;
        setUnread(true);
      }
      next = setTimeout(poll, AGAIN);
    }
    poll();
    return () => {
      left = true;
      clearTimeout(next);
    };
  }, [client, moduleId, open]);

  if (open !== null) {
    return (
      <Reader
        client={client}
        moduleId={moduleId}
        id={open}
        close={() => {
          setLast(open);
          setOpen(null);
        }}
      />
    );
  }

  return (
    <div className="flex flex-col gap-4">
      {unread && <Message>The pages could not be loaded. Reload the page.</Message>}
      {pages?.length === 0 && (
        <div className="max-w-2xl">
          <Panel>
            <p>No pages yet. Crawl the website on the Svenskalag tab.</p>
          </Panel>
        </div>
      )}
      {pages && pages.length > 0 && <List pages={pages} last={last} open={setOpen} />}
    </div>
  );
}
