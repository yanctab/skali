import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { AdminPage } from "../../../tiles/calendar/frontend/src/AdminPage";

it("has four tabs, each with its own settings", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const props = { client, moduleId: "calendar", tileId: "calendar-admin", params: {} };
  const page = renderToStaticMarkup(h(AdminPage, props));
  const tabs = [...page.matchAll(/role="tab"[^>]*>([^<]*)</g)].map((tab) => tab[1]);
  // The headings of each tab's view, in the order of the tabs
  const views = page
    .split('role="tabpanel"')
    .slice(1)
    .map((view) => [...view.matchAll(/<h2[^>]*>([^<]*)</g)].map((heading) => heading[1]));
  expect([tabs, views.slice(1)]).toEqual([
    ["Sources", "Post picture", "Post text", "Post by mail"],
    [
      ["Background", "Look", "Sample"],
      ["Templates", "Venues"],
      ["Weekly mail", "Recipients", "Send to everyone now", "Last sendings"],
    ],
  ]);
});

it("says under its title what the page is for", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const props = { client, moduleId: "calendar", tileId: "calendar-admin", params: {} };
  const page = renderToStaticMarkup(h(AdminPage, props));

  expect(page).toMatch(/>Calendar settings<\/h1><\/div><p [^>]*>[A-Z][^<]+\.<\/p>/);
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
