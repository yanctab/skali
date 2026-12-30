import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { addLink, OwnLinks } from "../../../tiles/calendar/frontend/src/OwnLinks";
import {
  clashesPath,
  eventsPath,
  noFilter,
  periodPath,
  readLinked,
} from "../../../tiles/calendar/frontend/src/query";
import { afterReset, savedCalendar } from "../../../tiles/calendar/frontend/src/savedFilter";
import { readClashes } from "../../../tiles/calendar/frontend/src/schedule";

const link = { coach: "Kim Berg", team: "F11" };
const shown = { filter: { ...noFilter, links: [link] }, view: "list" as const };

/** A server and a browser, as a logged-in user or a visitor meets them. */
function page(loggedIn: boolean) {
  const server = new Map<string, unknown>();
  const browser = new Map<string, string>();
  const client = {
    me: async () => (loggedIn ? { id: 1 } : null),
    readModule: async (_module: string, path: string) => ({ filter: server.get(path) ?? null }),
    writeModule: async (_module: string, _method: string, path: string, body: unknown) => {
      server.set(path, body);
    },
  } as unknown as TilePageProps["client"];
  const storage = {
    getItem: (key: string) => browser.get(key) ?? null,
    setItem: (key: string, value: string) => void browser.set(key, value),
    removeItem: (key: string) => void browser.delete(key),
  };
  // Each call is a page as it opens
  const calendar = () => savedCalendar(client, "calendar", "games", "/games", () => storage);
  return { server, browser, calendar };
}

it("finds a visitor's link again after a reload, in the browser", async () => {
  const { server, calendar } = page(false);
  await calendar().save(shown);
  expect([(await calendar().read())?.filter.links, server.size]).toEqual([[link], 0]);
});

it("does not move the browser's links to the server at login", async () => {
  const { server, browser, calendar } = page(true);
  browser.set("games", JSON.stringify({ links: [link] }));
  expect([await calendar().read(), server.size]).toEqual([null, 0]);
});

it("keeps a logged-in user's links on the server", async () => {
  const { server, browser, calendar } = page(true);
  await calendar().save(shown);
  expect([server.get("/games/filter"), browser.size]).toMatchObject([{ links: [link] }, 0]);
});

/** A client that says how it was asked. */
function asked() {
  const calls: unknown[] = [];
  const client = {
    readModule: async (_module: string, path: string) => void calls.push(["GET", path]),
    postModule: async (_module: string, path: string, body: unknown) =>
      void calls.push(["POST", path, body]),
  } as unknown as TilePageProps["client"];
  return { calls, client };
}

it("never puts the links, and so the names typed, in the address", () => {
  const filter = { ...noFilter, links: [link], clashes: true };
  const paths = [
    clashesPath(filter),
    eventsPath("/games", "2098-09-01", { earlier: false, offset: 0 }, filter),
    periodPath("/games", { from: "2098-09-01", to: "2098-09-07" }, filter),
  ];
  expect(paths.filter((path) => /link|Kim/.test(path))).toEqual([]);
});

it("sends the links in the body of what is read, and reads as usual without any", async () => {
  const { calls, client } = asked();
  await readLinked(client, "calendar", "/games?clashes=true", [link]);
  await readLinked(client, "calendar", "/games", []);
  await readClashes(client, "calendar", { ...noFilter, links: [link] });
  expect(calls).toEqual([
    ["POST", "/games?clashes=true", { links: [link] }],
    ["GET", "/games"],
    ["POST", "/games/clashes", { links: [link] }],
  ]);
});

it("keeps the own links at a reset, which clears the filter", async () => {
  const { calendar } = page(false);
  const filter = { ...shown.filter, season: "HT-98", clashes: true };
  const reset = afterReset(filter, "list");
  await calendar().save(reset.saved);
  expect([reset.filter, (await calendar().read())?.filter]).toEqual([
    { ...noFilter, links: [link] },
    { ...noFilter, links: [link] },
  ]);
});

it("saves nothing at a reset without links", () => {
  expect(afterReset({ ...noFilter, season: "HT-98" }, "list")).toEqual({
    filter: noFilter,
    saved: null,
  });
});

it("adds a link once, without the spaces around the name", () => {
  const added = addLink([link], " Alex ", "P12")!;
  expect([added, addLink(added, "alex", "P12"), addLink(added, "  ", "P12")]).toEqual([
    [link, { coach: "Alex", team: "P12" }],
    added,
    null,
  ]);
});

it("lists each link with a way to remove it, and offers the coaches and teams", () => {
  const html = renderToStaticMarkup(
    h(OwnLinks, {
      coaches: ["Kim Berg"],
      teams: ["F11", "P12"],
      links: [link],
      onChange: () => {},
    }),
  );
  const parts = [
    "Teams I also play in (1)",
    "Kim Berg plays in F11",
    ">Remove<",
    'value="Kim Berg"',
    'value="P12"',
    "Add team",
  ];
  expect(parts.filter((part) => !html.includes(part))).toEqual([]);
});

it("says so, outside the closed section, when the links could not be saved", () => {
  const html = (unsaved: boolean) =>
    renderToStaticMarkup(
      h(OwnLinks, { coaches: [], teams: ["F11"], links: [link], unsaved, onChange: () => {} }),
    );
  const told = "could not be saved";
  expect([html(true).split("<details")[0].includes(told), html(false).includes(told)]).toEqual([
    true,
    false,
  ]);
});
