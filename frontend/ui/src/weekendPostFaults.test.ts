import { createClient } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { said } from "../../../tiles/calendar/frontend/src/post/checks";
import { HeldNote, type Held } from "../../../tiles/calendar/frontend/src/post/HeldNote";
import { MailSchedule } from "../../../tiles/calendar/frontend/src/post/MailSchedule";
import {
  pageLead,
  PictureStep,
  WeekendPostPage,
} from "../../../tiles/calendar/frontend/src/post/WeekendPostPage";

const client = createClient(
  async () => Response.json({}),
  () => {},
  () => {},
);
const text = (markup: string) => markup.replace(/<[^>]+>/g, "").replace(/&#x27;/g, "'");

afterEach(() => setLanguage("en"));

it("says how many recipients an earlier send reached", () => {
  const sent = (reached: number) =>
    said({ code: "sent_already", blocks: false, by: "Example Admin", reached });
  const english = [sent(1), sent(2)];
  setLanguage("sv");

  expect([...english, sent(2)]).toEqual([
    expect.stringContaining("by Example Admin to 1 recipient."),
    expect.stringContaining("by Example Admin to 2 recipients."),
    expect.stringContaining("till 2 mottagare."),
  ]);
});

const step = (venues_set: boolean, rows: string[], unticked: string[] = []) =>
  text(
    renderToStaticMarkup(
      h(PictureStep, {
        moduleId: "calendar",
        post: {
          venues_set,
          left_out: { cancelled: 0, all_day: 0 },
          days: rows.map((id) => ({
            date: "2098-08-16",
            rows: [
              {
                id,
                starts_at: "2098-08-16T10:00",
                venue: "",
                host: null,
                opponent: null,
                chips: [],
              },
            ],
          })),
        },
        unticked: new Set(unticked),
        unwritten: false,
        picture: null,
        text: null,
        onText: () => {},
      }),
    ),
  );

it("says in step 2 why there is nothing to show after Generate", () => {
  expect([step(false, []), step(true, []), step(true, ["1"], ["1"])]).toEqual([
    expect.stringContaining("no picture or text, as no home venues are set"),
    expect.stringContaining("no home games to make a picture or text of"),
    expect.stringContaining("Tick at least one game in step 1"),
  ]);
});

it("promises a visitor no posting or mailing in the lead", () => {
  const page = renderToStaticMarkup(
    h(WeekendPostPage, { client, moduleId: "calendar", tileId: "weekend-post", params: {} }),
  );

  expect([pageLead(false), pageLead(true), text(page).includes(pageLead(false))]).toEqual([
    "The coming weekend's home games, as a picture and a text.",
    "The coming weekend's home games, ready to post and to mail.",
    true,
  ]);
});

const schedule = () =>
  text(
    renderToStaticMarkup(
      h(MailSchedule, {
        stored: { enabled: true, weekday: 5, subject_template: "" },
        save: async () => {},
      }),
    ),
  );

it("explains the subject's placeholder in the interface's language", () => {
  const english = schedule();
  setLanguage("sv");

  expect([english, schedule()]).toEqual([
    expect.stringContaining("{date} is replaced with the weekend's dates, such as 3–4 January."),
    expect.stringContaining("{date} byts mot helgens datum, till exempel 3–4 januari."),
  ]);
});

const held = (reason: string) =>
  text(
    renderToStaticMarkup(
      h(HeldNote, {
        held: {
          saturday: "2098-08-16",
          reason,
          game: "P12 – North IF",
          side: "away",
        } satisfies Held,
      }),
    ),
  );

it("says of a held weekly mail what to do, and promises no send that does not happen", () => {
  expect([held("no_background"), held("row_too_wide_for_area")]).toEqual([
    expect.stringMatching(/uploads one in Weekend post settings\. The mail is then sent/),
    expect.stringMatching(/shorten a name or untick a game in step 1, then send it in step 3/),
  ]);
});
