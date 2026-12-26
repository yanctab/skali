import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  askAccess,
  readAddress,
  SearchPage,
  searchAddress,
  searcher,
  type Searched,
  summary,
} from "../../../tiles/context/frontend/src/SearchPage";

/** A client whose every request the server answers with `status`. */
function answering(status: number) {
  const asked: string[] = [];
  const refused: boolean[] = [];
  const client = createClient(
    async (input) => {
      asked.push(String(input));
      return Response.json(status === 200 ? { hits: [] } : { reason: "forbidden" }, { status });
    },
    () => {},
    () => refused.push(true),
  );
  return { client, asked, refused };
}

describe("the context search page", () => {
  it("asks the server when it opens, so that a user without access is refused at once", async () => {
    const { client, asked, refused } = answering(403);
    await askAccess(client, "context");
    expect([asked, refused]).toEqual([["/api/modules/context/search"], [true]]);
  });

  it("shows no form before the server has answered", () => {
    const { client } = answering(200);
    const props = { client, moduleId: "context", tileId: "context-search", params: {} };
    expect(renderToStaticMarkup(h(SearchPage, props))).not.toContain("<form");
  });
});

describe("the address of the context search page", () => {
  it("holds the words and the open page, and is read back", () => {
    const at = { q: "fees & dues", page: 7 };
    const address = searchAddress(at);
    expect([address, readAddress(new URL(address, "https://club.example").search)]).toEqual([
      "/context/search?q=fees+%26+dues&page=7",
      at,
    ]);
  });

  it("is the bare route with nothing searched for and nothing open", () => {
    expect(searchAddress({ q: "", page: null })).toBe("/context/search");
  });

  it("opens no page for a page that is not a number", () => {
    expect(readAddress("?q=fees&page=../admin")).toEqual({ q: "fees", page: null });
  });
});

describe("the count of a context search", () => {
  const said = (...uploaded: boolean[]) =>
    summary({ query: "fees", hits: uploaded.map((uploaded) => ({ uploaded })) });

  it("is in words that fit pages, documents and both", () => {
    expect([said(false, false), said(true, true), said(false, true), said(true)]).toEqual([
      "2 results.",
      "2 results.",
      "2 results.",
      "1 result.",
    ]);
  });

  it("says of no hits and of as many as a search gives what to do next", () => {
    expect([said(), said(...Array<boolean>(20).fill(true))]).toEqual([
      "Nothing matches “fees”. Try fewer words or other ones.",
      "The 20 best results. Add a word to narrow the search.",
    ]);
  });
});

describe("an empty context search", () => {
  const nothing = { found: null, searching: false, failed: false };

  /** What the page shows after searching for each of `words` in turn. */
  async function shownAfter(status: number, ...words: string[]) {
    let shown: Searched | undefined;
    const searches = searcher(answering(status).client, "context", (now) => (shown = now));
    for (const wanted of words) await searches.run(wanted);
    return shown;
  }

  it("shows neither the hits nor the message of the search before it", async () => {
    expect(await shownAfter(200, "fees", "")).toEqual(nothing);
  });

  it("shows no message of a search that did not go through", async () => {
    expect(await shownAfter(500, "fees", "")).toEqual(nothing);
  });

  it("is not filled by a search still on its way", async () => {
    let shown: Searched | undefined;
    const searches = searcher(answering(200).client, "context", (now) => (shown = now));
    const earlier = searches.run("fees");
    await searches.run("");
    await earlier;
    expect(shown).toEqual(nothing);
  });
});
