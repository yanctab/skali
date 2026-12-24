import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { askAccess, SearchPage } from "../../../tiles/context/frontend/src/SearchPage";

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
