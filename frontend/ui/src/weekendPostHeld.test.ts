import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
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

  expect(said).toContain(`${game} is too wide for the area. Write a shorter one for the opponent`);
});

it("lists a held weekend in Sent lately as held, as the picture did not fit", () => {
  const sendings = [{ saturday: "2098-08-16", result: "held" as const, reason: "no_background" }];

  const list = text(renderToStaticMarkup(h(MailSendings, { sendings })));

  expect(list).toContain("Held: the picture did not fit");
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
