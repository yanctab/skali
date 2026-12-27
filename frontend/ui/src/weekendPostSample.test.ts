import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { PostPictureTab } from "../../../tiles/calendar/frontend/src/post/PostPictureTab";
import { SampleView } from "../../../tiles/calendar/frontend/src/post/Sample";
import { saveLook, type Look } from "../../../tiles/calendar/frontend/src/post/Look";
import { LookSaved } from "../../../tiles/calendar/frontend/src/post/LookSaved";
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

it("says whether saving the look updated the sample", async () => {
  const client = createClient(
    async () => Response.json({ sample_refused: "no_background" }),
    () => {},
    () => {},
  );

  const saved = await saveLook(client, "calendar", {} as Look);
  const said = renderToStaticMarkup(h(LookSaved, { sample: saved.sample }));
  const updated = renderToStaticMarkup(h(LookSaved, { sample: null }));

  expect({
    saved,
    said: [said.includes("Look saved."), said.includes("No background yet")],
    updated: updated.includes("Look saved and sample updated."),
  }).toEqual({
    saved: { refused: null, sample: "no_background" },
    said: [true, true],
    updated: true,
  });
});

it("has no panel of its own for the sample on the Picture tab", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );

  const tab = renderToStaticMarkup(h(PostPictureTab, { client, moduleId: "calendar" }));

  expect([tab.includes("Save as sample"), tab.includes(">Sample<")]).toEqual([false, false]);
});
