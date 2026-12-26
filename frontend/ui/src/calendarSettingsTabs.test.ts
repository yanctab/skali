import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { AdminPage } from "../../../tiles/calendar/frontend/src/AdminPage";

it("has the sources on the Sources tab, beside a tab for the weekend post", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const props = { client, moduleId: "calendar", tileId: "calendar-admin", params: {} };
  const page = renderToStaticMarkup(h(AdminPage, props));
  const tabs = [...page.matchAll(/role="tab"[^>]*>([^<]*)</g)].map((tab) => tab[1]);
  // What each tab's view holds, in the order of the tabs
  const [, , weekendPost] = page.split('role="tabpanel"');
  expect([tabs, weekendPost?.includes("The picture the weekend")]).toEqual([
    ["Sources", "Weekend post"],
    true,
  ]);
});

it("has its tabs on the band's foot", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const props = { client, moduleId: "calendar", tileId: "calendar-admin", params: {} };
  const [band, content] = renderToStaticMarkup(h(AdminPage, props)).split("data-page-body");

  expect([band.includes('role="tablist"'), content.includes('role="tablist"')]).toEqual([
    true,
    false,
  ]);
});
