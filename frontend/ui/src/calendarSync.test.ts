import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { Runs, type Run } from "../../../tiles/calendar/frontend/src/Runs";
import { SourceSync } from "../../../tiles/calendar/frontend/src/SyncPage";

const run: Run = {
  id: 1,
  trigger: "schedule",
  started_at: "2098-08-01T05:00:00+02:00",
  result: "ok",
  added: 3,
  updated: 2,
  cancelled: 1,
  deleted: 0,
  error: null,
  skipped: [],
  skipped_count: 0,
};

const show = (sync_daily: boolean) =>
  renderToStaticMarkup(
    h(SourceSync, {
      source: { id: 1, name: "Club", sync_daily },
      sync: async () => run,
      read: async () => ({ runs: [] }),
    }),
  );

it("shows each source with Sync now and whether it syncs daily", () => {
  const [daily, byHand] = [show(true), show(false)];
  expect([
    daily.includes("Club"),
    daily.includes("Sync now"),
    daily.includes("Syncs daily"),
    byHand.includes("By hand only"),
  ]).toEqual([true, true, true, true]);
});

it("shows the last runs with when, by what and how they ended", () => {
  const runs = renderToStaticMarkup(
    h(Runs, {
      runs: [run, { ...run, id: 2, trigger: "manual", result: "failed", error: "no answer" }],
    }),
  )
    // A colon in a row's lead has a span of its own and is read with its time
    .replaceAll('<span class="normal-nums">:</span>', ":");
  expect([
    runs.includes("05:00"),
    runs.includes("Daily"),
    runs.includes("3 added, 2 updated, 1 cancelled, 0 deleted"),
    runs.includes("Sync now"),
    runs.includes("no answer"),
  ]).toEqual([true, true, true, true, true]);
});

it("says how many events a sync skipped, with each one's date, title and reason", () => {
  const runs = renderToStaticMarkup(
    h(Runs, {
      runs: [
        {
          ...run,
          skipped: [
            { title: "Utan tid", date: null, reason: "no_start" },
            { title: "Weekly run", date: "2098-08-10", reason: "recurrence_not_understood" },
          ],
          skipped_count: 7,
        },
      ],
    }),
  );
  expect([
    runs.includes("7 events skipped"),
    runs.includes("no date, Utan tid: no readable start"),
    runs.includes("10 Aug 2098, Weekly run: recurrence not understood"),
    runs.includes("and 5 more"),
  ]).toEqual([true, true, true, true]);
});

it("says nothing of skipped events when there are none", () => {
  expect(renderToStaticMarkup(h(Runs, { runs: [run] }))).not.toContain("skipped");
});

const failedFor = (why: Run["why"]) => {
  const failed: Run = { ...run, result: "failed", error: "the server's own English", why };
  return renderToStaticMarkup(h(Runs, { runs: [failed] })).replace(/<[^>]+>/g, "");
};

it.each<[NonNullable<Run["why"]>, string, string]>([
  [
    { code: "connect_timed_out" },
    "could not connect to the calendar server within 30 seconds",
    "det gick inte att ansluta till kalenderservern inom 30 sekunder",
  ],
  [
    { code: "timed_out" },
    "the calendar server did not answer within 60 seconds",
    "kalenderservern svarade inte inom 60 sekunder",
  ],
  [
    { code: "redirected" },
    "the calendar address redirects to one that is not https, or more than 5 times",
    "kalenderns adress skickar vidare till en adress som inte är https, eller mer än 5 gånger",
  ],
  [
    { code: "address_not_https" },
    "the calendar address is not an https address",
    "kalenderns adress är inte en https-adress",
  ],
  [
    { code: "unreachable" },
    "could not connect to the calendar server",
    "det gick inte att ansluta till kalenderservern",
  ],
  [{ code: "not_fetched" }, "could not fetch the calendar", "det gick inte att hämta kalendern"],
  [{ code: "file_not_read" }, "could not read the file", "det gick inte att läsa filen"],
  [
    { code: "server_answered", status: 404 },
    "the calendar server answered 404",
    "kalenderservern svarade 404",
  ],
  [
    { code: "too_large", megabytes: 20 },
    "the calendar is larger than 20 MB",
    "kalendern är större än 20 MB",
  ],
  [
    { code: "not_a_calendar" },
    "the feed is not a calendar, or it is cut off",
    "det som hämtades är inte en kalender, eller så är den avklippt",
  ],
  [{ code: "not_utf8" }, "the feed is not UTF-8 text", "det som hämtades är inte UTF-8-text"],
  [{ code: "not_written" }, "the events could not be written", "aktiviteterna kunde inte sparas"],
  [
    { code: "would_delete", deleted: 3, stored: 4, from: "2098-07-02" },
    "it would delete 3 of the 4 stored events from 2 Jul 2098 on, which is more than half",
    "den skulle radera 3 av 4 sparade aktiviteter från 2 juli 2098 och framåt, mer än hälften",
  ],
])("says why a sync failed in the chosen language: %o", (why, english, swedish) => {
  const inEnglish = failedFor(why);
  setLanguage("sv");
  const inSwedish = failedFor(why);
  setLanguage("en");

  expect([inEnglish, inSwedish]).toEqual([
    expect.stringContaining(english),
    expect.stringContaining(swedish),
  ]);
});

it("shows the reason as stored for a run that has no code", () => {
  expect(failedFor(null)).toContain("own English");
});
