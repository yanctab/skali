import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { PostMailTab } from "../../../tiles/calendar/frontend/src/post/PostMailTab";

it("has a button that sends the post to the admin's own address", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const tab = renderToStaticMarkup(h(PostMailTab, { client, moduleId: "calendar" }));

  expect(tab).toMatch(/<button[^>]*>(<span>)?Send now to me</);
});
