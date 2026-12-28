import type { Client } from "@skali/client";
import {
  Button,
  FileText,
  Message,
  Panel,
  Row,
  RowList,
  SectionTitle,
  compareNames,
} from "@skali/kit";
import { useEffect, useState } from "react";
import { ChangedOn } from "./Listed";
import { at, type Listed, Reader, Source, Status } from "./Reader";

/** Between two reads of the list, so that what a crawl stores turns up. */
const AGAIN = 10_000;

interface ListProps {
  pages: Listed[];
  /** The page read last, whose button gets the focus back. */
  last: number | null;
  open: (id: number) => void;
}

/** The pages under their sections, both sorted by name. */
export function bySection<T extends Pick<Listed, "id" | "section" | "title">>(
  pages: T[],
): [string, T[]][] {
  const sections = [...new Set(pages.map((page) => page.section))].sort(compareNames);
  return sections.map((section) => [
    section,
    pages
      .filter((page) => page.section === section)
      .sort((a, b) => compareNames(a.title, b.title) || a.id - b.id),
  ]);
}

function List({ pages, last, open }: ListProps) {
  return (
    <div className="flex max-w-2xl flex-col gap-4">
      {bySection(pages).map(([section, inSection]) => (
        <Panel key={section}>
          <SectionTitle icon={<FileText size={20} />}>{section || "No section"}</SectionTitle>
          <RowList>
            {inSection.map((page) => (
              <Row
                key={page.id}
                lead={<ChangedOn changed={page.changed} />}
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
      {pages?.length === 0 && (
        <div className="max-w-2xl">
          <Panel>
            <p>No pages yet. Crawl the website on the Svenskalag tab.</p>
          </Panel>
        </div>
      )}
      {pages && pages.length > 0 && <List pages={pages} last={last} open={setOpen} />}
      {/* Below the list: above it would be the band */}
      {unread && <Message>The pages could not be loaded. Reload the page.</Message>}
    </div>
  );
}
