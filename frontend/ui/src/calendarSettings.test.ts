import { ApiError, createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { AdminPage } from "../../../tiles/calendar/frontend/src/AdminPage";
import {
  fields,
  refusal,
  SourceForm,
  values,
} from "../../../tiles/calendar/frontend/src/SourceForm";
import { SourceList } from "../../../tiles/calendar/frontend/src/Sources";

const source = {
  id: 1,
  name: "Club",
  sync_daily: false,
  kind: "svenskalag" as const,
  url: "https://calendar.example/feed.ics?key=private-key",
  team_suffix: "Example Club",
  cup_words: ["Cup"],
  practice_words: ["träning", "practice"],
  timezone: "Europe/Stockholm",
  events: 12,
};

it("has a Sources tab on the settings page", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const props = { client, moduleId: "calendar", tileId: "calendar-admin", params: {} };
  const page = renderToStaticMarkup(h(AdminPage, props));
  const tabs = [...page.matchAll(/role="tab"[^>]*>([^<]*)</g)].map((tab) => tab[1]);
  expect(tabs).toEqual(["Sources"]);
});

it("lists each source with its events and how it syncs, without the calendar address", () => {
  const list = renderToStaticMarkup(
    h(SourceList, { sources: [source], save: async () => {}, remove: async () => {} }),
  );
  expect([
    list.includes("Club"),
    list.includes("12 events"),
    list.includes("By hand only"),
    list.includes("Edit"),
    list.includes("Delete"),
    list.includes("private-key"),
  ]).toEqual([true, true, true, true, true, false]);
});

it("starts a new source with the default practice word and timezone, synced daily", () => {
  const form = renderToStaticMarkup(h(SourceForm, { source: null, save: async () => {} }));
  const inputs = [...form.matchAll(/<input[^>]* value="([^"]*)"/g)].map((input) => input[1]);
  expect([inputs, form.includes('checked=""')]).toEqual([
    ["", "", "", "", "träning", "Europe/Stockholm"],
    true,
  ]);
});

it("saves what the form holds, the words parted at commas", () => {
  expect(values(fields(source))).toEqual({
    name: "Club",
    sync_daily: false,
    kind: "svenskalag",
    url: source.url,
    team_suffix: "Example Club",
    cup_words: ["Cup"],
    practice_words: ["träning", " practice"],
    timezone: "Europe/Stockholm",
  });
});

it("says each reason for a refusal in words of its own", () => {
  const said = ["name_empty", "name_taken", "url_not_https", "timezone_unknown"].map((reason) =>
    refusal(new ApiError(400, reason)),
  );
  expect(new Set([...said, refusal(new ApiError(500, null))]).size).toBe(5);
});
