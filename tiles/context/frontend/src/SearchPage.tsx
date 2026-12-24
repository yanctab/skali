import type { Client } from "@skali/client";
import {
  Badge,
  Button,
  FormField,
  Message,
  PageLayout,
  Panel,
  Row,
  RowList,
  TextInput,
  type TilePageProps,
} from "@skali/kit";
import { type FormEvent, useEffect, useState } from "react";
import { at, dayMonth, Reader, Source } from "./Reader";

/** A page that matches, with its best chunk, as `GET /search` has it. */
interface Hit {
  page_id: number;
  title: string;
  heading_path: string[];
  extract: string;
  url: string;
  fetched: string;
  changed: string;
  stale: boolean;
  uploaded: boolean;
}

/** The most pages a search gives. */
const MOST = 20;

/** What the last search asked for and got. */
interface Found {
  query: string;
  hits: Hit[];
}

function summary({ query, hits }: Found) {
  if (hits.length === 0) return `No page matches “${query}”. Try fewer words or other ones.`;
  if (hits.length === MOST) return `The ${MOST} best pages. Add a word to narrow the search.`;
  return hits.length === 1 ? "1 page matches." : `${hits.length} pages match.`;
}

interface HitsProps {
  hits: Hit[];
  /** The page read last, whose button gets the focus back. */
  last: number | null;
  open: (id: number) => void;
}

export function Hits({ hits, last, open }: HitsProps) {
  return (
    <Panel>
      <RowList>
        {hits.map((hit) => (
          <Row
            key={hit.page_id}
            lead={
              <>
                <span className="text-sm text-muted">Changed</span>
                <span className="font-semibold">{dayMonth.format(new Date(hit.changed))}</span>
                <span className="text-sm text-muted">{new Date(hit.changed).getFullYear()}</span>
              </>
            }
            title={hit.title || "Untitled"}
            marks={
              <>
                {hit.stale && <Badge tone="accent">Stale</Badge>}
                <Button
                  variant="secondary"
                  size="sm"
                  autoFocus={hit.page_id === last}
                  aria-label={`Open ${hit.title || hit.url}`}
                  onClick={() => open(hit.page_id)}
                >
                  Open
                </Button>
              </>
            }
          >
            {hit.heading_path.length > 0 && <p>Under {hit.heading_path.join(" › ")}</p>}
            <p className="my-1 text-base text-text">{hit.extract}</p>
            {hit.url && (
              <p>
                <Source url={hit.url} />
              </p>
            )}
            <p>
              {hit.uploaded ? "Uploaded" : "Fetched"} {at(hit.fetched)}
            </p>
          </Row>
        ))}
      </RowList>
    </Panel>
  );
}

/**
 * A search for nothing, which the server answers only a user who may search:
 * the client the shell gives a page shows that one who may not is refused.
 */
export async function askAccess(client: Client, moduleId: string): Promise<void> {
  // Another failure is left to the search, which says that it did not go through
  await client.readModule(moduleId, "/search").catch(() => {});
}

/** The page of the `context-search` tile: what the library has on some words. */
export function SearchPage({ client, moduleId }: TilePageProps) {
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<Found | null>(null);
  const [searching, setSearching] = useState(false);
  const [failed, setFailed] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const [last, setLast] = useState<number | null>(null);
  // The server has been asked whether this user may search
  const [ready, setReady] = useState(false);

  useEffect(() => {
    askAccess(client, moduleId).then(() => setReady(true));
  }, [client, moduleId]);

  async function search(event: FormEvent) {
    event.preventDefault();
    const wanted = query.trim();
    if (!wanted || searching) return;
    setSearching(true);
    setFailed(false);
    setLast(null);
    try {
      const { hits } = await client.readModule<{ hits: Hit[] }>(
        moduleId,
        `/search?${new URLSearchParams({ q: wanted })}`,
      );
      setFound({ query: wanted, hits });
    } catch {
      setFound(null);
      setFailed(true);
    }
    setSearching(false);
  }

  return (
    <PageLayout title="Context search">
      {!ready ? null : open !== null ? (
        <Reader
          client={client}
          moduleId={moduleId}
          path={`/pages/${open}`}
          back="Back to the results"
          close={() => {
            setLast(open);
            setOpen(null);
          }}
        />
      ) : (
        <div className="flex max-w-2xl flex-col gap-4">
          <Panel>
            <form role="search" onSubmit={search} className="flex flex-col items-start gap-3">
              <div className="w-full">
                <FormField
                  label="Search the library"
                  hint='All words must match. "A phrase", or and -word work too.'
                >
                  <TextInput
                    type="search"
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                  />
                </FormField>
              </div>
              <Button type="submit" aria-disabled={searching}>
                Search
              </Button>
            </form>
          </Panel>
          {failed && <Message>The search did not go through. Try it again.</Message>}
          <p role="status" className="text-muted">
            {searching ? "Searching…" : found && summary(found)}
          </p>
          {found && found.hits.length > 0 && <Hits hits={found.hits} last={last} open={setOpen} />}
        </div>
      )}
    </PageLayout>
  );
}
