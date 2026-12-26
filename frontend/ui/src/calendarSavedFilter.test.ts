import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { pages } from "../../../tiles/calendar/frontend/src";
import { savedCalendar } from "../../../tiles/calendar/frontend/src/savedFilter";

const picked = {
  filter: {
    teams: ["P12"],
    season: "HT-98",
    kinds: ["match" as const],
    origins: ["manual" as const],
    club: false,
  },
  view: "month" as const,
};
// As the server and the browser both keep it
const kept = {
  teams: ["P12"],
  season: "HT-98",
  kinds: ["match"],
  origins: ["manual"],
  club_events: false,
  view: "month",
};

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
  const calendar = () => savedCalendar(client, "calendar", "games", "/games", () => storage);
  return { server, browser, calendar };
}

it("restores the filter and view from the server for a logged-in user", async () => {
  const { server, browser, calendar } = page(true);
  server.set("/games/filter", kept);
  browser.set("games", JSON.stringify({ ...kept, view: "day" }));
  expect(await calendar().read()).toEqual(picked);
});

it("restores the filter and view from the browser for a visitor", async () => {
  const { server, browser, calendar } = page(false);
  server.set("/games/filter", { ...kept, view: "day" });
  browser.set("games", JSON.stringify(kept));
  expect(await calendar().read()).toEqual(picked);
});

it("passes over what the browser holds that is no filter", async () => {
  const { browser, calendar } = page(false);
  const read = [];
  for (const text of ["not JSON", "null", '{"teams":"P12"}']) {
    browser.set("games", text);
    read.push(await calendar().read());
  }
  expect(read).toEqual([null, null, null]);
});

it("saves each change on the server for a logged-in user, the last one last", async () => {
  const { server, browser, calendar } = page(true);
  const saved = calendar();
  await Promise.all([saved.save({ ...picked, view: "day" }), saved.save(picked)]);
  expect([server.get("/games/filter"), browser.size]).toEqual([kept, 0]);
});

it("saves each change in the browser for a visitor, under the tile's id", async () => {
  const { server, browser, calendar } = page(false);
  await calendar().save(picked);
  expect([JSON.parse(browser.get("games")!), server.size]).toEqual([kept, 0]);
});

it("clears the saved filter on the server and in the browser", async () => {
  const cleared = [];
  for (const loggedIn of [true, false]) {
    const { calendar } = page(loggedIn);
    await calendar().save(picked);
    await calendar().save(null);
    cleared.push(await calendar().read());
  }
  expect(cleared).toEqual([null, null]);
});

it("has a reset beside the filters of every calendar", () => {
  const without = ["/calendar", "/calendar/team", "/calendar/games"].filter((route) => {
    // Rendered without effects, so nothing is read: the client is never used
    const props = { client: {}, moduleId: "calendar", tileId: "calendar", params: {} };
    return !renderToStaticMarkup(h(pages[route]!, props as TilePageProps)).includes(">Reset<");
  });
  expect(without).toEqual([]);
});
