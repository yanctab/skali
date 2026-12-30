import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { pages } from "../../../tiles/calendar/frontend/src";
import { openCalendar } from "../../../tiles/calendar/frontend/src/CalendarPage";
import { savedCalendar } from "../../../tiles/calendar/frontend/src/savedFilter";

const picked = {
  filter: {
    teams: ["P12"],
    coaches: ["Kim Berg"],
    season: "HT-98",
    kinds: ["match" as const],
    origins: ["manual" as const],
    club: false,
    clashes: true,
    otherHalls: true,
    links: [],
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
  coaches: ["Kim Berg"],
  clashes: true,
  other_halls: true,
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

it("reads a filter saved before coaches could be picked", async () => {
  const { browser, calendar } = page(false);
  const added = ["coaches", "clashes", "other_halls"];
  const old = Object.fromEntries(Object.entries(kept).filter(([key]) => !added.includes(key)));
  browser.set("games", JSON.stringify(old));
  expect((await calendar().read())?.filter).toEqual({
    ...picked.filter,
    coaches: [],
    clashes: false,
    otherHalls: false,
  });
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

/** What a page opens with: `kept` saved, and the lists there are to pick from. */
function opening(lists: { teams?: string[]; seasons?: string[] }) {
  const { server, calendar } = page(true);
  server.set("/games/filter", { ...kept, teams: ["P12", "F9"] });
  const client = {
    readModule: async (_module: string, path: string) => {
      if (path === "/games/teams" && lists.teams) return { teams: lists.teams };
      if (path === "/games/seasons" && lists.seasons) {
        return { seasons: lists.seasons.map((name) => ({ name })) };
      }
      throw new Error("not read");
    },
  } as unknown as TilePageProps["client"];
  const saved = calendar();
  return { server, saved, opened: openCalendar(client, "calendar", "/games", saved) };
}

it("drops a saved team and season that are no longer there when the page opens", async () => {
  const { opened } = opening({ teams: ["F9"], seasons: ["VT-99"] });
  expect((await opened).shown?.filter).toEqual({ ...picked.filter, teams: ["F9"], season: "" });
});

it("keeps what was saved where the teams and seasons cannot be read", async () => {
  const { opened } = opening({});
  const { shown, failed } = await opened;
  expect([shown?.filter, failed]).toEqual([{ ...picked.filter, teams: ["P12", "F9"] }, true]);
});

it("leaves the dropped ones out of what is saved at the next change", async () => {
  const { server, saved, opened } = opening({ teams: ["F9"], seasons: ["VT-99"] });
  const { filter } = (await opened).shown!;
  await saved.save({ filter, view: "day" });
  expect(server.get("/games/filter")).toEqual({
    ...kept,
    teams: ["F9"],
    season: "",
    view: "day",
  });
});
