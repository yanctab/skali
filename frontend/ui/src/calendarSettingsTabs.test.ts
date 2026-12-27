import { createClient } from "@skali/client";
import { createElement as h, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { pages } from "../../../tiles/calendar/frontend/src";

const client = createClient(
  async () => Response.json({}),
  () => {},
  () => {},
);

/** The page at `route` as the panel draws it, for the tile `tileId`. */
const drawn = (route: string, tileId: string) =>
  renderToStaticMarkup(
    h(pages[route] as ComponentType<Record<string, unknown>>, {
      client,
      moduleId: "calendar",
      tileId,
      params: {},
    }),
  );
const calendarSettings = () => drawn("/calendar/admin", "calendar-admin");
const postSettings = () => drawn("/calendar/weekend-post-admin", "weekend-post-admin");

const tabsOf = (page: string) =>
  [...page.matchAll(/role="tab"[^>]*>([^<]*)</g)].map((tab) => tab[1]);

it("has only the sources in the calendar's settings", () => {
  const page = calendarSettings();

  expect([
    tabsOf(page),
    page.includes(">Add source<"),
    /Background|Templates|Weekly mail|weekend post/.test(page),
  ]).toEqual([[], true, false]);
});

it("has three tabs for the weekend post, each with its own settings", () => {
  const page = postSettings();
  // The headings of each tab's view, in the order of the tabs
  const views = page
    .split('role="tabpanel"')
    .slice(1)
    .map((view) => [...view.matchAll(/<h2[^>]*>([^<]*)</g)].map((heading) => heading[1]));
  expect([tabsOf(page), views]).toEqual([
    ["Picture", "Text and venues", "Recipients and weekly mail"],
    [
      ["Background", "Look", "Sample"],
      ["Templates", "Venues"],
      ["Weekly mail", "Recipients", "Send to everyone now", "Last sendings"],
    ],
  ]);
});

it.each([
  ["Calendar settings", calendarSettings],
  ["Weekend post settings", postSettings],
])("says under the title %s what the page is for", (title, page) => {
  expect(page()).toMatch(new RegExp(`>${title}</h1><p [^>]*>[A-Z][^<]+\\.</p>`));
});

it("has the weekend post's tabs on the band's foot", () => {
  const [band, content] = postSettings().split("data-page-body");

  expect([band.includes('role="tablist"'), content.includes('role="tablist"')]).toEqual([
    true,
    false,
  ]);
});
