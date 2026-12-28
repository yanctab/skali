import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { readPreview } from "../../../tiles/calendar/frontend/src/post/MailStep";
import { WeekendPostPage } from "../../../tiles/calendar/frontend/src/post/WeekendPostPage";

const client = createClient(
  async () => Response.json({}),
  () => {},
  () => {},
);
const page = () =>
  renderToStaticMarkup(
    h(WeekendPostPage, { client, moduleId: "calendar", tileId: "weekend-post", params: {} }),
  );

it("shows the three numbered steps and Sent lately at the foot", () => {
  const headings = [...page().matchAll(/<h2[^>]*>([^<]+)</g)].map(([, text]) => text);

  expect(headings).toEqual([
    "1. The weekend and its games",
    "2. Picture and text",
    "3. Send by mail",
    "Sent lately",
  ]);
});

it("reads the mail's preview of the ticked games, their shorter names and the text", async () => {
  const sent: string[] = [];
  const asked = createClient(
    async (path, init) => {
      sent.push(`${init?.method} ${String(path)} ${String(init?.body)}`);
      return Response.json({});
    },
    () => {},
    () => {},
  );

  await readPreview(asked, "calendar", {
    rows: ["7"],
    names: { "7": { home: "P12" } },
    text: "Hi",
  });

  expect(sent).toEqual([
    'POST /api/modules/calendar/weekend-post/mail/preview {"rows":["7"],"names":{"7":{"home":"P12"}},"text":"Hi"}',
  ]);
});
