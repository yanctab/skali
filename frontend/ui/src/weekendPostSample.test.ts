import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { SampleView } from "../../../tiles/games/frontend/src/post/Sample";
import { WeekendPostPage } from "../../../tiles/games/frontend/src/post/WeekendPostPage";

it("shows the sample before Generate, or that there is none", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const page = renderToStaticMarkup(
    h(WeekendPostPage, { client, moduleId: "games", tileId: "weekend-post", params: {} }),
  );
  const missing = renderToStaticMarkup(
    h(SampleView, { moduleId: "games", missing: true, onMissing: () => {} }),
  );

  expect({
    page: page.includes('src="/api/modules/games/weekend-post/sample"'),
    missing: [missing.includes("No sample yet"), missing.includes("<img")],
  }).toEqual({ page: true, missing: [true, false] });
});
