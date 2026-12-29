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
import { type FormEvent, useEffect, useMemo, useState } from "react";
import { ChangedOn } from "./Listed";
import { at, Reader, Source } from "./Reader";
import { contextTexts } from "./texts";

/** A page that matches, with its best chunk, as `GET /search` has it. */
interface Hit {
  id: number;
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

export function summary({ query, hits }: { query: string; hits: unknown[] }) {
  if (hits.length === 0) return contextTexts.nothingMatches(query);
  if (hits.length === MOST) return contextTexts.bestResults(MOST);
  return contextTexts.results(hits.length);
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
            key={hit.id}
            lead={<ChangedOn changed={hit.changed} document={hit.uploaded} />}
            title={hit.title || contextTexts.untitled}
            marks={
              <>
                {hit.stale && <Badge tone="accent">{contextTexts.stale}</Badge>}
                <Button
                  variant="secondary"
                  size="sm"
                  autoFocus={hit.id === last}
                  aria-label={contextTexts.openPage(hit.title || hit.url)}
                  onClick={() => open(hit.id)}
                >
                  {contextTexts.open}
                </Button>
              </>
            }
          >
            {hit.heading_path.length > 0 && (
              <p>{contextTexts.under(hit.heading_path.join(" › "))}</p>
            )}
            <p className="my-1 text-text">{hit.extract}</p>
            {hit.url && (
              <p>
                <Source url={hit.url} />
              </p>
            )}
            <p>
              {hit.uploaded
                ? contextTexts.documentUploadedAt(at(hit.fetched))
                : contextTexts.fetchedAt(at(hit.fetched))}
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
 * The address of a search for `wanted`, put into the browser's history: a new
 * step for other words than those searched for `now`, so that Back leads there.
 */
export function searchFor(
  history: Pick<History, "state" | "pushState" | "replaceState">,
  now: string,
  wanted: string,
): Address {
  const next = { q: wanted, page: null };
  const how = wanted === now ? "replaceState" : "pushState";
  history[how](history.state, "", searchAddress(next));
  return next;
}

/**
 * A search for nothing, which the server answers only a user who may search:
 * the client the shell gives a page shows that one who may not is refused.
 */
export async function askAccess(client: Client, moduleId: string): Promise<void> {
  // Another failure is left to the search, which says that it did not go through
  await client.readModule(moduleId, "/search").catch(() => {});
}

/** What the page shows of its searching. */
export interface Searched {
  found: Found | null;
  searching: boolean;
  failed: boolean;
}

const NOT_SEARCHED: Searched = { found: null, searching: false, failed: false };

/** The page's searches, where the last one asked for wins: `show` is given what to show. */
export function searcher(client: Client, moduleId: string, show: (now: Searched) => void) {
  // The words of the last search, sent to the server unless there are none
  let asked = "";
  let shown = NOT_SEARCHED;
  function change(next: Searched) {
    shown = next;
    show(next);
  }
  return {
    asked: () => asked,
    async run(wanted: string) {
      // The same words are on their way already
      if (wanted === asked && shown.searching) return;
      asked = wanted;
      if (!wanted) return change(NOT_SEARCHED);
      // Other words do not stand above the results of these
      const found = shown.found?.query === wanted ? shown.found : null;
      change({ found, searching: true, failed: false });
      try {
        const { hits } = await client.readModule<{ hits: Hit[] }>(
          moduleId,
          `/search?${new URLSearchParams({ q: wanted })}`,
        );
        // A later search has taken over
        if (asked !== wanted) return;
        change({ found: { query: wanted, hits }, searching: false, failed: false });
      } catch {
        if (asked !== wanted) return;
        change({ found: null, searching: false, failed: true });
      }
    },
  };
}

/** The page of the `context-search` tile: what the library has on some words. */
export function SearchPage({ client, moduleId }: TilePageProps) {
  const [query, setQuery] = useState("");
  const [{ found, searching, failed }, setSearched] = useState(NOT_SEARCHED);
  const searches = useMemo(() => searcher(client, moduleId, setSearched), [client, moduleId]);
  const [at, setAt] = useState(NOWHERE);
  const [last, setLast] = useState<number | null>(null);
  // The server has been asked whether this user may search
  const [ready, setReady] = useState(false);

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
    if (!ready || at.q === searches.asked()) return;
    // Back or forward to other words: no hit of theirs was read last
    setLast(null);
    searches.run(at.q);
  }, [ready, at.q]);

  // Not through the shell's router, which a tile page may not import (ADR 0014)
  function go(next: Address, how: "pushState" | "replaceState", state = window.history.state) {
    window.history[how](state, "", searchAddress(next));
    setAt(next);
  }

  function search(event: FormEvent) {
    event.preventDefault();
    const wanted = query.trim();
    setLast(null);
    setAt(searchFor(window.history, at.q, wanted));
    searches.run(wanted);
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
    <PageLayout title={contextTexts.searchTitle} lead={contextTexts.searchLead}>
      {!ready ? null : at.page !== null ? (
        <Reader
          key={at.page}
          client={client}
          moduleId={moduleId}
          path={`/pages/${at.page}`}
          back={at.q ? contextTexts.backToResults : contextTexts.backToSearch}
          close={close}
        />
      ) : (
        <div className="flex max-w-2xl flex-col gap-4">
          <Panel>
            <form role="search" onSubmit={search} className="flex flex-col items-start gap-3">
              <div className="w-full">
                <FormField label={contextTexts.searchLabel} hint={contextTexts.searchHint}>
                  <TextInput
                    type="search"
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                  />
                </FormField>
              </div>
              <Button type="submit">{contextTexts.search}</Button>
            </form>
          </Panel>
          {failed && <Message>{contextTexts.searchFailed}</Message>}
          <p role="status" className="wrap-anywhere text-muted">
            {searching ? contextTexts.searching : found && summary(found)}
          </p>
          {found && found.hits.length > 0 && <Hits hits={found.hits} last={last} open={open} />}
        </div>
      )}
    </PageLayout>
  );
}
