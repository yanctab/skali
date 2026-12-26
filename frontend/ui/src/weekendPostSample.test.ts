import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { SampleView } from "../../../tiles/calendar/frontend/src/post/Sample";
import { saveSample } from "../../../tiles/calendar/frontend/src/post/SaveSample";
import { WeekendPostPage } from "../../../tiles/calendar/frontend/src/post/WeekendPostPage";

it("shows the sample before Generate, or that there is none", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const page = renderToStaticMarkup(
    h(WeekendPostPage, { client, moduleId: "calendar", tileId: "weekend-post", params: {} }),
  );
  const missing = renderToStaticMarkup(
    h(SampleView, { moduleId: "calendar", missing: true, onMissing: () => {} }),
  );

  expect({
    page: page.includes('src="/api/modules/calendar/weekend-post/sample"'),
    missing: [missing.includes("No sample yet"), missing.includes("<img")],
  }).toEqual({ page: true, missing: [true, false] });
});

it("saves the sample, or says why none was saved", async () => {
  const sent: string[] = [];
  const client = createClient(
    async (path, init) => {
      sent.push(`${init?.method} ${String(path)}`);
      return sent.length === 1
        ? new Response(null, { status: 204 })
        : Response.json({ reason: "no_background" }, { status: 409 });
    },
    () => {},
    () => {},
  );

  const saved = await saveSample(client, "calendar");
  const refused = await saveSample(client, "calendar");

  expect({ sent: sent[0], saved, refused }).toEqual({
    sent: "POST /api/modules/calendar/admin/weekend-post/sample",
    saved: null,
    refused: "No background yet. Upload one above, then save the sample.",
  });
});
