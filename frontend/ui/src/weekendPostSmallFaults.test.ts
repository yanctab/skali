import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it, vi } from "vitest";
import { MailRecipients } from "../../../tiles/calendar/frontend/src/post/MailRecipients";
import { said, type Check } from "../../../tiles/calendar/frontend/src/post/checks";
import { PostRows } from "../../../tiles/calendar/frontend/src/post/PostRows";
import { refusal, saveSchedule } from "../../../tiles/calendar/frontend/src/post/MailSchedule";

afterEach(() => setLanguage("en"));

it("keeps Remove at its own width beside a long address, which breaks instead", () => {
  const markup = renderToStaticMarkup(
    h(MailRecipients, {
      recipients: [{ id: 1, address: "a.very.long.address.of.a.member@sports.club.example" }],
      add: async () => {},
      remove: async () => {},
    }),
  );

  expect(markup).toMatch(/<span class="shrink-0"><button/);
});

const stored = { enabled: true, weekday: 7, subject_template: "Home games, {date}" };

it("does not send a subject of more than 150 characters, as the server would not take it", async () => {
  const save = vi.fn(async () => {});
  const long = saveSchedule(save, stored, { ...stored, subject_template: "a".repeat(151) });

  await expect(long).rejects.toMatchObject({ reason: "subject_too_long" });
  expect(save).not.toHaveBeenCalled();
});

it("says in either language that a subject is too long", () => {
  const english = refusal("subject_too_long");
  setLanguage("sv");

  expect([english, refusal("subject_too_long")]).toEqual([
    "The subject is over 150 characters. Write a shorter one.",
    "Ämnesraden är över 150 tecken. Skriv en kortare.",
  ]);
});

/** The list of step 1 with one game of none of our teams, as its words. */
const listed = (names: Parameters<typeof PostRows>[0]["names"]) =>
  renderToStaticMarkup(
    h(PostRows, {
      post: {
        venues_set: true,
        left_out: { cancelled: 0, all_day: 0 },
        days: [
          {
            date: "2098-08-16",
            rows: [
              {
                id: "1",
                starts_at: "2098-08-16T12:00:00",
                venue: "",
                host: "South BK",
                opponent: "West IBK",
                chips: [],
              },
            ],
          },
        ],
      },
      unticked: new Set<string>(),
      onTick: () => {},
      onName: () => {},
      names,
    }),
  ).replace(/<[^>]+>/g, "");

it("lists both clubs of a game without one of our teams, with their shorter names", () => {
  expect([listed({}), listed({ "1": { home: "South" } })]).toEqual([
    expect.stringContaining("South BK–West IBK"),
    expect.stringContaining("South–West IBK"),
  ]);
});

it("does not call a too wide home side our team, as it may be another club", () => {
  const check: Check = {
    code: "row_too_wide_for_area",
    blocks: true,
    side: "home",
    game: "a game",
  };
  const english = said(check);
  setLanguage("sv");

  expect([english, said(check)]).toEqual([
    expect.stringContaining("for the home team"),
    expect.stringContaining("namn på hemmalaget"),
  ]);
});
