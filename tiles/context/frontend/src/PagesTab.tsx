import type { Client } from "@skali/client";
import { Button, Message, Panel, Row, RowList, SectionTitle } from "@skali/kit";
import { useEffect, useState } from "react";
import { at, dayMonth, type Listed, Reader, Source, Status } from "./Reader";

/** Between two reads of the list, so that what a crawl stores turns up. */
const AGAIN = 10_000;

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
        path={`/admin/pages/${open}`}
        back="All pages"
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
