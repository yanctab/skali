import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage } from "@skali/kit/language";
import { expect, it } from "vitest";
import { HeldNote, type Held } from "../../../tiles/calendar/frontend/src/post/HeldNote";
import { MailRecipients } from "../../../tiles/calendar/frontend/src/post/MailRecipients";
import { MailSendings } from "../../../tiles/calendar/frontend/src/post/MailSendings";

const text = (markup: string) => markup.replace(/<[^>]+>/g, "");

const note = (held: Held) => text(renderToStaticMarkup(h(HeldNote, { held })));

it("says that the weekly mail is held, for which weekend and why", () => {
  const said = note({ saturday: "2098-08-16", reason: "no_background", game: null, side: null });

  expect(said).toMatch(
    /^The weekly mail for the weekend of .*16.* is held.*There is no background picture/,
  );
});

it("says in which game and whose name is too wide", () => {
  const game = "Saturday 10:00 P12 – North IF";

  const said = note({
    saturday: "2098-08-16",
    reason: "row_too_wide_for_area",
    game,
    side: "away",
  });

  expect(said).toContain(`opponent&#x27;s name is too wide in ${game}.`);
});

const listed = (reason: string) => {
  const sendings = [{ saturday: "2098-08-16", result: "held" as const, reason }];
  return text(renderToStaticMarkup(h(MailSendings, { sendings })));
};

it("lists a held weekend in Sent lately as held, as the picture did not fit", () => {
  expect([listed("row_too_wide_for_area"), listed("too_many_games_for_area")]).toEqual([
    expect.stringContaining("Held: the picture did not fit"),
    expect.stringContaining("Held: the picture did not fit"),
  ]);
});

it("lists a weekend held for a missing background as that", () => {
  expect(listed("no_background")).toContain("Held: there is no background picture");
});

it("lists a weekend whose picture could not be drawn as that", () => {
  expect(listed("not_drawn")).toContain("Held: the picture could not be drawn");
});

it("says once what to shorten or untick when the games do not fit", () => {
  const held = (reason: string) =>
    note({
      saturday: "2098-08-16",
      reason,
      game: "Saturday 10:00 P12 – North IF",
      side: "home",
    });

  expect(
    [held("row_too_wide_for_area"), held("too_many_games_for_area")].map(
      (said) => said.match(/untick/g)?.length,
    ),
  ).toEqual([1, 1]);
});

it("writes the day of the weekend as running text does in Swedish", () => {
  setLanguage("sv");
  const said = note({ saturday: "2098-08-16", reason: "no_background", game: null, side: null });
  setLanguage("en");

  expect(said).toMatch(/helgen lördag 16/);
});

it("says of an empty held list that every admin is told", () => {
  const markup = renderToStaticMarkup(
    h(MailRecipients, {
      recipients: [],
      list: "held",
      add: async () => {},
      remove: async () => {},
    }),
  );

  expect(text(markup)).toContain("Every admin is told");
});

it("says of a picture that could not be drawn only that, and to upload a new background", () => {
  const held = { saturday: "2098-08-16", reason: "render_failed", game: null, side: null };
  const english = note(held);
  setLanguage("sv");
  const swedish = note(held);
  setLanguage("en");

  expect([english, swedish]).toEqual([
    expect.stringMatching(
      /is held\. The picture could not be drawn\. Upload a new background on the Picture tab/,
    ),
    expect.stringMatching(
      /hålls\. Bilden gick inte att rita\. Ladda upp en ny bakgrund på fliken Bild/,
    ),
  ]);
  expect(`${english} ${swedish}`).not.toMatch(/untick|shorten|avmarkera|korta|kan inte skickas/i);
});
