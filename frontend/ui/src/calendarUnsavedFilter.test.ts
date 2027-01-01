import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { noFilter } from "../../../tiles/calendar/frontend/src/query";
import {
  reportedSaves,
  savedCalendar,
  type Shown,
} from "../../../tiles/calendar/frontend/src/savedFilter";
import { calendarTexts } from "../../../tiles/calendar/frontend/src/texts";
import { FilterUnsaved } from "../../../tiles/calendar/frontend/src/FilterUnsaved";

const shown: Shown = { filter: noFilter, view: "month" };

/** A page over saves that work or fail as told, and what it then shows. */
function page() {
  const server = { down: false, kept: null as Shown | null };
  let unsaved = false;
  const saves = reportedSaves(
    {
      save: async (picked) => {
        if (server.down) throw new Error("down");
        server.kept = picked;
      },
    },
    (now) => (unsaved = now),
  );
  const message = () =>
    renderToStaticMarkup(h(FilterUnsaved, { unsaved, onRetry: () => undefined }));
  return { server, saves, message };
}

it("says on the page that the filter or view was not saved", async () => {
  const { server, saves, message } = page();
  server.down = true;
  await saves.save(shown);
  expect(message()).toContain(calendarTexts.filterUnsaved);
});

it("takes the message away when a later save works", async () => {
  const { server, saves, message } = page();
  server.down = true;
  await saves.save(shown);
  server.down = false;
  await saves.save({ ...shown, view: "list" });
  expect(message()).toBe("");
});

it("can save again after who is logged in could not be asked", async () => {
  let asked = 0;
  const client = {
    me: async () => {
      if (asked++ === 0) throw new Error("down");
      return { id: 1 };
    },
    writeModule: async () => undefined,
  } as unknown as TilePageProps["client"];
  const calendar = savedCalendar(client, "calendar", "games", "/games");
  let unsaved = false;
  const saves = reportedSaves(calendar, (now) => (unsaved = now));
  await saves.save(shown);
  await saves.save(shown);
  expect(unsaved).toBe(false);
});
