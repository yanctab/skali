import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { AdminPage } from "../../../tiles/games/frontend/src/AdminPage";

it("has the seasons on the Seasons tab, beside a tab for the weekend post", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const props = { client, moduleId: "games", tileId: "games-admin", params: {} };
  const page = renderToStaticMarkup(h(AdminPage, props));
  const tabs = [...page.matchAll(/role="tab"[^>]*>([^<]*)</g)].map((tab) => tab[1]);
  // What each tab's view holds, in the order of the tabs
  const [, seasons, weekendPost] = page.split('role="tabpanel"');
  expect([tabs, seasons?.includes("New season"), weekendPost?.includes("<form")]).toEqual([
    ["Seasons", "Weekend post"],
    true,
    false,
  ]);
});
