import { ApiError, type MailSettings, type MailSettingsChange } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { GeneralPage } from "./GeneralPage";
import { mailDraft, MailSettingsView, saveMail, type MailRefusal } from "./MailSettings";
import { mailTexts } from "./texts/mail";

const stored: MailSettings = {
  source: "stored",
  state: "configured",
  settings: {
    host: "smtp.club.example",
    port: 587,
    tls: "starttls",
    user: "panel",
    from: "panel@club.example",
    from_name: "Example Club",
    test_inbox: false,
  },
  password_set: true,
  problem: null,
  key: true,
};

const none: MailSettings = {
  source: "none",
  state: "not_configured",
  settings: null,
  password_set: false,
  problem: null,
  key: true,
};

const deployment: MailSettings = { ...stored, source: "deployment" };

const view = (mail: MailSettings = stored, refusal: MailRefusal = {}) =>
  renderToStaticMarkup(
    createElement(MailSettingsView, {
      mail,
      draft: mailDraft(mail),
      refusal,
      waiting: false,
      saved: false,
      onWrite: () => undefined,
      onSave: () => undefined,
    }),
  );

/** The `input` under this label. */
const input = (html: string, label: string) =>
  new RegExp(`>${label}</span><input[^>]*>`).exec(html)?.[0] ?? "";

/** What `saveMail` sends for this draft. */
async function sent(draft: Partial<ReturnType<typeof mailDraft>>, mail = stored) {
  const changes: MailSettingsChange[] = [];
  await saveMail(async (change) => void changes.push(change), { ...mailDraft(mail), ...draft });
  return changes[0];
}

const refusedWith = (reason: string) =>
  saveMail(() => Promise.reject(new ApiError(400, reason)), mailDraft(stored));

describe("the Mail part of the General page", () => {
  it("shows the stored settings in fields to change, with Save", () => {
    expect(input(view(), "Server")).toContain('value="smtp.club.example"');
    expect(input(view(), "Server")).not.toContain("readOnly");
    expect(view()).toContain("Save mail server");
  });

  it("says where the settings come from", () => {
    expect(view()).toContain("These settings are stored in skali.");
    expect(view(deployment)).toContain("Set by the deployment.");
    expect(view(none)).toContain("Nothing is stored yet.");
  });

  it("says whether mail is set up", () => {
    expect(view()).toContain(">Set up<");
    expect(view(none)).toContain(">Not set up<");
    expect(view(none)).toContain("No mail can be sent until a server is set up here.");
  });

  it("has no password in its field, and says in it that one is set", () => {
    expect(input(view(), "Password")).toContain('value=""');
    expect(input(view(), "Password")).toContain('placeholder="A password is set"');
    expect(input(view(none), "Password")).not.toContain("A password is set");
  });

  it("leaves an untouched password out of a save", async () => {
    expect(await sent({})).toEqual({
      host: "smtp.club.example",
      port: 587,
      tls: "starttls",
      user: "panel",
      from: "panel@club.example",
      from_name: "Example Club",
      test_inbox: false,
    });
  });

  it("sends a password that was typed", async () => {
    expect((await sent({ password: " pass word " })).password).toBe(" pass word ");
  });

  it("sends no user or password with no encryption", async () => {
    const change = await sent({ tls: "none", password: "typed" });
    expect([change.user, change.password]).toEqual([undefined, undefined]);
  });

  it("shows the deployment's settings read-only, with no Save", () => {
    const html = view(deployment);
    for (const label of ["Server", "Port", "User", "Password", "Sender address", "Sender name"]) {
      expect(input(html, label)).toContain("readOnly");
    }
    expect(html).toMatch(/<select[^>]*disabled/);
    expect(html).toMatch(/<input[^>]*disabled=""[^>]*type="checkbox"/);
    expect(html).not.toContain("<button");
  });

  it("shows the test-inbox mark", () => {
    const html = view({
      ...stored,
      state: "test_inbox",
      settings: { ...stored.settings!, test_inbox: true },
    });
    expect(html).toContain(">Test inbox<");
    expect(html).toContain("nobody gets what is sent to it");
    expect(view()).not.toContain("nobody gets what is sent to it");
  });

  it("says that a password stored with another key is to be typed again", () => {
    const html = view({
      ...stored,
      state: "password_unreadable",
      problem: "password_unreadable",
    });
    expect(html).toContain("The password was stored with another key. Type it again.");
    expect(html).toContain(">Not set up<");
  });

  it("says that the deployment has no key, and takes no password", () => {
    const html = view({ ...none, key: false });
    expect(html).toContain("The deployment has no key, so a password cannot be stored.");
    expect(input(html, "Password")).toContain("disabled");
  });

  it("shows why a change was refused, at its field", async () => {
    const refusal = await refusedWith("mail_bad_sender");
    expect(refusal).toEqual({ from: "Type one address only, as name@domain." });
    expect(view(stored, refusal!)).toMatch(/aria-invalid="true"[\s\S]*Type one address only/);
  });

  it("refuses a port that is no number without asking the server", async () => {
    expect(await sent({ port: "mail" })).toBeUndefined();
  });

  it("says under User that it is usually the sender address", () => {
    expect(view()).toContain("Usually the same as the sender address");
  });

  it("says under Sender name where it is shown", () => {
    expect(view()).toContain("Shown in the inbox instead of the address.");
  });

  it("is written from its text files in the chosen language", () => {
    setLanguage("sv");
    try {
      const html =
        renderToStaticMarkup(createElement(GeneralPage)) + view() + view(deployment) + view(none);
      // The other texts come only in other states, or after an answer from the server
      const shown = [
        mailTexts.title,
        mailTexts.loading,
        mailTexts.setUp,
        mailTexts.notSetUp,
        mailTexts.nothingStored,
        mailTexts.fromStored,
        mailTexts.fromNowhere,
        mailTexts.deploymentTitle,
        mailTexts.server,
        mailTexts.port,
        mailTexts.encryption,
        mailTexts.noEncryption,
        mailTexts.user,
        mailTexts.userHint,
        mailTexts.password,
        mailTexts.passwordIsSet,
        mailTexts.sender,
        mailTexts.senderName,
        mailTexts.senderNameHint,
        mailTexts.isTestInbox,
        mailTexts.save,
      ];
      expect(shown.filter((text) => !html.includes(text))).toEqual([]);
    } finally {
      setLanguage("en");
    }
  });
});
