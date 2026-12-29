import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { questions } from "../../../tiles/calendar/frontend/src/post/MailSendToAll";
import {
  MailStepView,
  sendToEveryone,
  sendToMe,
  type Check,
  type MailPreview,
} from "../../../tiles/calendar/frontend/src/post/MailStep";

const preview: MailPreview = {
  saturday: "2098-08-16",
  sunday: "2098-08-17",
  from: "noreply@example.org",
  recipients: { count: 2, addresses: ["ann@club.example", "bo@club.example"] },
  subject: "Home games",
  text: "Here is the post",
  png_base64: "UE5H",
  picture_refused: null,
  no_picture_line: null,
  checks: [],
};

const view = (over: Partial<MailPreview> = {}) =>
  renderToStaticMarkup(h(MailStepView, { preview: { ...preview, ...over } }));

/** The notes of the page: their tone and words. */
const notes = (markup: string) =>
  [...markup.matchAll(/<p data-tone="(\w+)"[^>]*>.*?<span[^>]*>([^<]*)<\/span><\/p>/g)].map(
    ([, tone, text]) => [tone, text],
  );

const checks: Check[] = [
  { code: "no_background", blocks: true },
  { code: "test_inbox", blocks: false },
  {
    code: "sent_already",
    blocks: false,
    sent_at: "2098-08-10T12:00:00Z",
    by: "Ann Admin",
    reached: 2,
  },
];

describe("the problems", () => {
  it("are errors when they block, and warnings for a test inbox and an earlier sending", () => {
    expect(notes(view({ checks }))).toEqual([
      ["error", "There is no background picture. An admin uploads one in Weekend post settings."],
      ["warning", "The mail server is a test inbox: nobody gets the mail."],
      ["warning", expect.stringMatching(/was sent on .*10 Aug.* by Ann Admin to 2 recipients\./)],
    ]);
  });

  it("name the game and the name that is too wide", () => {
    const wide: Check = {
      code: "row_too_wide_for_area",
      blocks: true,
      game: "P12 – North IF",
      side: "home",
    };

    expect(notes(view({ checks: [wide] }))).toEqual([
      ["error", expect.stringContaining("The text of P12 – North IF is too wide")],
    ]);
  });

  it("link to no settings, which someone granted only the tile cannot open", () => {
    const every = [
      "mail_not_configured",
      "mail_password_unreadable",
      "no_recipients",
      "no_home_games",
      "no_rows",
      "too_many_games_for_area",
    ].map((code) => ({ code, blocks: true }));
    const markup = view({ checks: [...checks, ...every] });

    expect([notes(markup).length, markup.includes("href=")]).toEqual([9, false]);
  });
});

describe("the mail's preview", () => {
  /** What is read, without the markup. */
  const read = (markup: string) => markup.replace(/<[^>]+>/g, "|").replace(/\|+/g, "|");

  it("shows from, to, subject, text and the picture as the mail will arrive", () => {
    const markup = view();

    expect([read(markup), markup.includes('src="data:image/png;base64,UE5H"')]).toEqual([
      expect.stringContaining(
        "|From|noreply@example.org|To|ann@club.example, bo@club.example|Subject|Home games|Text|Here is the post|Picture|",
      ),
      true,
    ]);
  });

  it("says why there is no picture, as the mail does", () => {
    const markup = view({
      png_base64: null,
      picture_refused: "no_background",
      no_picture_line: "The picture could not be made: there is no background.",
    });

    expect([read(markup), markup.includes("<img")]).toEqual([
      expect.stringContaining("|Picture|The picture could not be made: there is no background.|"),
      false,
    ]);
  });

  it("comes after the problems", () => {
    const markup = view({ checks });

    expect(markup.lastIndexOf("data-tone=")).toBeLessThan(markup.indexOf("Home games"));
  });
});

describe("sending", () => {
  /** The attributes of the button with these words. */
  const button = (markup: string, words: string) =>
    [...markup.matchAll(/<button([^>]*)>(?:<span>)?([^<]*)</g)].find(
      ([, , text]) => text === words,
    )?.[1];
  const me = "To me first";
  const everyone = "To everyone (2 recipients)";

  it("offers To me first, outlined, and then To everyone in a tinted box, after the mail", () => {
    const markup = view();
    const tinted = markup.indexOf("bg-primary-tint p-4");

    expect([
      button(markup, me)?.includes("border-primary-ink/"),
      markup.indexOf("Home games") < markup.indexOf(me),
      markup.indexOf(me) < tinted,
      tinted < markup.indexOf(everyone),
    ]).toEqual([true, true, true, true]);
  });

  it("holds back what a check stops: no recipients only the send to everyone", () => {
    const markup = view({ checks: [{ code: "no_recipients", blocks: true }] });
    const held = (words: string) => button(markup, words)?.includes('aria-disabled="true"');

    expect([held(me), held(everyone)]).toEqual([false, true]);
  });

  it("asks with the weekend, the games and the recipients", () => {
    expect(questions(preview, 2)).toEqual([
      {
        lines: ["Send the post for 16–17 August, with 2 home games, to 2 recipients?"],
        confirm: "Send to everyone",
      },
    ]);
  });

  it("repeats the warnings, and asks again when the weekend was sent already", () => {
    const asked = questions({ ...preview, png_base64: null, checks: checks.slice(1) }, 1);

    expect(asked).toEqual([
      {
        lines: [
          "Send the post for 16–17 August, with 1 home game, to 2 recipients?",
          "The mail server is a test inbox: nobody gets the mail.",
          expect.stringMatching(/was sent on .* by Ann Admin/),
          "The mail has no picture.",
        ],
        confirm: "Send to everyone",
      },
      {
        lines: ["It has been sent already. Send it again to 2 recipients?"],
        confirm: "Send again",
      },
    ]);
  });

  it("sends to the caller, and to everyone with what was seen of the weekend", async () => {
    const sent: string[] = [];
    const client = createClient(
      async (path, init) => {
        sent.push(`${String(path).split("/mail/")[1]} ${String(init?.body)}`);
        return Response.json({ result: "sent", reason: null });
      },
      () => {},
      () => {},
    );

    await sendToMe(client, "calendar", { rows: ["7"], text: "Hi" });
    await sendToEveryone(client, "calendar", { rows: ["7"] }, { ...preview, checks });

    expect(sent).toEqual([
      'send-to-me {"rows":["7"],"text":"Hi"}',
      'send-to-all {"rows":["7"],"saturday":"2098-08-16","sent_at":"2098-08-10T12:00:00Z"}',
    ]);
  });
});
