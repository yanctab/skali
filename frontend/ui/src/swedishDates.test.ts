// How Swedish writes a day beside other words: the weekday small, `kl.` before a time.

import { dateFormat } from "@skali/kit";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { EventDetails } from "../../../tiles/calendar/frontend/src/EventDetails";
import { period } from "../../../tiles/calendar/frontend/src/view";
import { Latest as LatestCrawl } from "../../../tiles/context/frontend/src/CrawlStatus";
import { Latest as LatestSync } from "../../../tiles/teams/frontend/src/SyncStatus";
import { GeneralSettingsView } from "./GeneralPage";

afterEach(() => setLanguage("en"));

const inBoth = <T>(written: () => T) =>
  ["sv", "en"].map((code) => {
    setLanguage(code);
    return written();
  });

const text = (html: string) => html.replace(/<[^>]*>/g, "\n");

it("puts kl. before the time of a date, and not before a time on its own", () => {
  const time = new Date("2026-12-29T16:16:00Z");
  const clock = { hour: "2-digit", minute: "2-digit", timeZone: "UTC" } as const;
  const date = { day: "numeric", month: "short", ...clock } as const;
  const full = { year: "numeric", month: "long", day: "numeric", ...clock } as const;
  expect(inBoth(() => [date, full, clock].map((as) => dateFormat(as).format(time)))).toEqual([
    ["29 dec. kl. 16:16", "29 december 2026 kl. 16:16", "16:16"],
    ["29 Dec, 16:16", "29 December 2026 at 16:16", "16:16"],
  ]);
});

const cup = {
  id: 1,
  origin: "manual",
  kind: "cup",
  status: "scheduled",
  team: "F11",
  home: null,
  away: null,
  series: null,
  title: "Cup",
  starts_at: "2098-09-01T18:00:00+02:00",
  ends_at: "2098-09-02T12:00:00+02:00",
  all_day: false,
  gathers_at: "2098-09-01T18:00:00+02:00",
  venue: "",
};

const details = (event: object) =>
  text(
    renderToStaticMarkup(h(EventDetails, { event, read: async () => "", onClose() {} } as never)),
  );

it("writes the start and the end of an event over two days with kl.", () => {
  expect(inBoth(() => details(cup).match(/^.* 2098\b.*$/gm))).toEqual([
    ["Måndag 1 september 2098 kl. 18:00", "Tisdag 2 september 2098 kl. 12:00"],
    ["Monday 1 September 2098, 18:00", "Tuesday 2 September 2098, 12:00"],
  ]);
});

it("writes the second day of a range with a small letter", () => {
  setLanguage("sv");
  expect([
    period("week", "2098-09-01").title,
    details({ ...cup, all_day: true, ends_at: "2098-09-03T00:00:00+02:00" }).match(
      /^.* 2098\b.*$/m,
    )?.[0],
  ]).toEqual([
    "Måndag 1 september 2098 – söndag 7 september 2098",
    "Måndag 1 september 2098 – tisdag 2 september 2098",
  ]);
});

it("writes the local time of the General page with kl.", () => {
  setLanguage("sv");
  const html = renderToStaticMarkup(
    h(GeneralSettingsView, {
      written: "UTC",
      refusal: null,
      now: new Date("2026-12-27T02:05:00Z"),
      onWrite() {},
      waiting: false,
      onSave() {},
    } as never),
  );
  expect(html).toContain("söndag 27 december kl. 02:05");
});

const run = {
  id: 1,
  started: "2026-03-02T12:00:00Z",
  ended: "2026-03-02T12:01:00Z",
  started_by: null,
  status: "done",
  errors: [],
  new: 0,
  changed: 0,
  unchanged: 0,
  removed: 0,
  added: 0,
  updated: 0,
  delisted: 0,
  returned: 0,
  teams: {
    added: [],
    updated: [],
    delisted: [],
    returned: [],
    without_coaches: [],
    lost_coaches: [],
    lost_practices: [],
  },
  unread: [],
};

it("writes when a crawl and a team sync ended with kl.", () => {
  setLanguage("sv");
  const ended = [LatestCrawl, LatestSync].map((Latest) =>
    text(renderToStaticMarkup(h(Latest as never, { run, now: run.ended } as never))),
  );
  for (const shown of ended) expect(shown).toMatch(/2 mars kl\. \d\d:\d\d/);
});
