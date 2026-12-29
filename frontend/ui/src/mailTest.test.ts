import { type MailTest } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MailTestView, type MailTestOutcome } from "./MailTest";
import { mailTexts } from "./texts/mail";

const sent: MailTest = {
  failure: null,
  code: null,
  to: "ann@club.example",
  server: "smtp.club.example:587",
  test_inbox: false,
};

const failed = (failure: MailTest["failure"], code: string | null = null): MailTest => ({
  ...sent,
  failure,
  code,
});

const view = (outcome: MailTestOutcome | null = null, waiting = false, user?: string) =>
  renderToStaticMarkup(
    createElement(MailTestView, { outcome, waiting, user, onSend: () => undefined }),
  ).replaceAll("&#x27;", "'");

/** What is read out as something that went wrong. */
const alert = (html: string) => /role="alert".*?<span[^>]*>([^<]*)<\/span>/.exec(html)?.[1];
/** What is read out as news. */
const status = (html: string) => /role="status"[^>]*>([^<]*)</.exec(html)?.[1];

describe("the test mail of the Mail part", () => {
  it("is sent with a button that says to whom, by the saved settings", () => {
    const html = view();
    expect(html).toMatch(/<button type="button"[^>]*><span>Send a test mail to me</);
    expect(html).toContain("It is sent with the saved settings.");
    expect(status(html)).toBe("");
  });

  it("says that it is sending, on a button that keeps the focus", () => {
    const html = view(null, true);
    expect(html).toContain('aria-disabled="true"');
    expect(html).not.toContain('disabled=""');
    expect(status(html)).toBe("Sending the test mail.");
  });

  it("says that it was sent, and to which address", () => {
    expect(status(view(sent))).toBe("The test mail was sent to ann@club.example.");
  });

  it("says that it went to the test inbox", () => {
    expect(status(view({ ...sent, test_inbox: true }))).toBe(
      "The test mail to ann@club.example went to the test inbox. Nobody gets it in their own mail.",
    );
  });

  it.each([
    [failed("not_configured"), "No mail server is set up. Save one, then send the test again."],
    [failed("password_unreadable"), "The password was stored with another key. Type it again."],
    [
      failed("unreachable"),
      "skali cannot reach smtp.club.example:587. Check the server and the port.",
    ],
    [
      failed("encryption"),
      "skali cannot make an encrypted connection to smtp.club.example:587. " +
        "Check the encryption, the port and the server's certificate.",
    ],
    [failed("login"), "The server did not accept the user or the password."],
    [
      failed("refused", "550"),
      "The server refused the address (550). Check the sender address and your own.",
    ],
    [
      failed("timed_out"),
      "smtp.club.example:587 did not answer in time. Check the server and the port.",
    ],
    [failed("not_sent"), "The test mail was not sent. Try again."],
  ])("says what to do about %o", (result, words) => {
    const html = view(result);
    expect(alert(html)).toBe(words);
    expect(status(html)).toBe("");
  });

  it("says that many services want the whole address, for a user with no @", () => {
    expect([
      alert(view(failed("login"), false, "panel")),
      alert(view(failed("login"), false, "panel@club.example")),
    ]).toEqual([
      "The server did not accept the user or the password. " +
        "Many mail services want the whole email address as the user.",
      "The server did not accept the user or the password.",
    ]);
  });

  it("says so when skali did not answer", () => {
    expect(alert(view("unanswered"))).toBe("Could not send the test mail. Try again.");
  });

  it("is written in the chosen language", () => {
    setLanguage("sv");
    try {
      const html = view(failed("login"));
      expect(html).toContain(mailTexts.sendTest);
      expect(alert(html)).toBe("Servern godtog inte användaren eller lösenordet.");
    } finally {
      setLanguage("en");
    }
  });
});
