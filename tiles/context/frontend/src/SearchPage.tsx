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
import { type FormEvent, useEffect, useRef, useState } from "react";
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

/** What the page's address holds: the words searched for, and the page open. */
interface Address {
  q: string;
  page: number | null;
}

const NOWHERE: Address = { q: "", page: null };

/** The page's address, so that an open page can be linked and reloaded. */
export function searchAddress({ q, page }: Address): string {
  const params = new URLSearchParams();
  if (q) params.set("q", q);
  if (page !== null) params.set("page", String(page));
  return params.size > 0 ? `/context/search?${params}` : "/context/search";
}

/** Anyone can write an address, so only a number names a page. */
export function readAddress(search: string): Address {
  const params = new URLSearchParams(search);
  const page = params.get("page") ?? "";
  return { q: params.get("q")?.trim() ?? "", page: /^\d+$/.test(page) ? Number(page) : null };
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
  const [at, setAt] = useState(NOWHERE);
  const [last, setLast] = useState<number | null>(null);
  // The server has been asked whether this user may search
  const [ready, setReady] = useState(false);
  // The words last sent to the server
  const asked = useRef("");

  useEffect(() => {
    askAccess(client, moduleId).then(() => setReady(true));
  }, [client, moduleId]);

  // On a load of the page, and on the browser's back and forward
  useEffect(() => {
    function read() {
      const now = readAddress(window.location.search);
      setAt(now);
      setQuery(now.q);
    }
    read();
    window.addEventListener("popstate", read);
    return () => window.removeEventListener("popstate", read);
  }, []);

  useEffect(() => {
    if (ready && at.q && at.q !== asked.current) run(at.q);
  }, [ready, at.q]);

  async function run(wanted: string) {
    asked.current = wanted;
    setSearching(true);
    setFailed(false);
    try {
      const { hits } = await client.readModule<{ hits: Hit[] }>(
        moduleId,
        `/search?${new URLSearchParams({ q: wanted })}`,
      );
      // A later search has taken over
      if (asked.current !== wanted) return;
      setFound({ query: wanted, hits });
    } catch {
      if (asked.current !== wanted) return;
      setFound(null);
      setFailed(true);
    }
    setSearching(false);
  }

  // Not through the shell's router, which a tile page may not import (ADR 0014)
  function go(next: Address, how: "pushState" | "replaceState", state = window.history.state) {
    window.history[how](state, "", searchAddress(next));
    setAt(next);
  }

  function search(event: FormEvent) {
    event.preventDefault();
    const wanted = query.trim();
    if (!wanted || searching) return;
    setLast(null);
    go({ q: wanted, page: null }, "replaceState");
    run(wanted);
  }

  function open(page: number) {
    setLast(page);
    go({ q: at.q, page }, "pushState", { ...window.history.state, opened: true });
  }

  function close() {
    setLast(at.page);
    // Back over the entry that opening made; a linked page has none
    if (window.history.state?.opened) window.history.back();
    else go({ q: at.q, page: null }, "replaceState");
  }

  return (
    <PageLayout title="Context search">
      {!ready ? null : at.page !== null ? (
        <Reader
          key={at.page}
          client={client}
          moduleId={moduleId}
          path={`/pages/${at.page}`}
          back={at.q ? "Back to the results" : "Back to the search"}
          close={close}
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
          {found && found.hits.length > 0 && <Hits hits={found.hits} last={last} open={open} />}
        </div>
      )}
    </PageLayout>
  );
}
