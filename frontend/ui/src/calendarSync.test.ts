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
