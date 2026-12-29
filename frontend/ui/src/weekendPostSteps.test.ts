import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { readPreview } from "../../../tiles/calendar/frontend/src/post/MailStep";
import {
  SenderSteps,
  WeekendPostPage,
} from "../../../tiles/calendar/frontend/src/post/WeekendPostPage";

const client = createClient(
  async () => Response.json({}),
  () => {},
  () => {},
);
const page = () =>
  renderToStaticMarkup(
    h(WeekendPostPage, { client, moduleId: "calendar", tileId: "weekend-post", params: {} }),
  );

const headings = (markup: string) =>
  [...markup.matchAll(/<h2[^>]*>([^<]+)</g)].map(([, text]) => text);

const senderSteps = () =>
  renderToStaticMarkup(
    h(SenderSteps, {
      record: { lately: null, failed: false },
      client,
      moduleId: "calendar",
      asked: null,
      version: 0,
      onSent: () => {},
      onRowsChanged: () => {},
    }),
  );

it("shows the first two steps before it is known who may send", () => {
  expect(headings(page())).toEqual(["1. The weekend and its games", "2. Picture and text"]);
});

it("has the third step and Sent lately at the foot for one who may send", () => {
  expect(headings(senderSteps())).toEqual(["3. Send by mail", "Sent lately"]);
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
