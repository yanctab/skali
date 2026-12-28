import { ApiError, type Settings, type SettingsChange } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { GeneralPage, GeneralSettingsView, saveTimezone } from "./GeneralPage";
import { generalTexts } from "./texts/general";

const settings: Settings = { timezone: "Europe/Stockholm", language: "en" };

const nothing = () => undefined;

const view = (written = settings.timezone, refusal: string | null = null, waiting = false) =>
  renderToStaticMarkup(
    createElement(GeneralSettingsView, {
      written,
      refusal,
      now: new Date("2026-12-26T13:05:00Z"),
      onWrite: nothing,
      waiting,
      onSave: nothing,
    }),
  );

describe("the General page", () => {
  it("has the timezone field, with the zone that applies", () => {
    expect(view()).toMatch(/>Timezone<\/span><input[^>]*value="Europe\/Stockholm"/);
  });

  it("shows the local time in the chosen zone", () => {
    expect(view("Pacific/Auckland")).toContain("Sunday 27 December, 02:05");
  });

  it("shows no time for a name that is not a zone", () => {
    expect(view("Europe/Atlan")).not.toContain("Local time there");
  });

  it("shows the time for a zone written in other letter case, which is saved as the list spells it", async () => {
    expect(view("pacific/AUCKLAND")).toContain("Sunday 27 December, 02:05");

    const sent: SettingsChange[] = [];
    await saveTimezone(async (change) => void sent.push(change), "pacific/AUCKLAND");
    expect(sent).toEqual([{ timezone: "Pacific/Auckland" }]);
  });

  it("shows no time for a name the browser takes but that is not in the list", () => {
    expect(view("us/eastern")).not.toContain("Local time there");
  });

  it("keeps the keyboard focus on Save while it saves", () => {
    const [button] = /<button[^>]*>/.exec(view(settings.timezone, null, true))!;
    expect(button).toContain('aria-disabled="true"');
    expect(button).not.toMatch(/\sdisabled=/);
  });

  it("offers every tz name to search, UTC too", () => {
    expect(view()).toMatch(/<input[^>]*list="[^"]+"[\s\S]*<option value="Pacific\/Auckland">/);
    expect(view()).toContain('<option value="UTC">');
  });

  it("saves the chosen zone with the button", async () => {
    expect(view()).toMatch(/<button type="submit"[^>]*><span>Save<\/span><\/button>/);

    const sent: SettingsChange[] = [];
    await saveTimezone(async (change) => void sent.push(change), "Pacific/Auckland");
    expect(sent).toEqual([{ timezone: "Pacific/Auckland" }]);
  });

  it("shows why a zone was refused at the field", async () => {
    const refuse = () => Promise.reject(new ApiError(400, "timezone_unknown"));
    const refusal = await saveTimezone(refuse, "Europe/Atlantis");
    expect(view("Europe/Atlantis", refusal)).toMatch(
      /aria-invalid="true"[\s\S]*That timezone is not known\. Choose one from the list\./,
    );
  });

  it("is written from its text files in the chosen language", async () => {
    setLanguage("sv");
    try {
      const refuse = () => Promise.reject(new ApiError(400, "timezone_unknown"));
      const refusal = await saveTimezone(refuse, "Europe/Atlantis");
      const html =
        renderToStaticMarkup(createElement(GeneralPage)) + view(settings.timezone, refusal);
      // The other texts come only after an answer from the server
      const shown = [
        generalTexts.title,
        generalTexts.lead,
        generalTexts.loading,
        generalTexts.time,
        generalTexts.timezone,
        generalTexts.timezoneHint,
        generalTexts.localTime,
        generalTexts.unknownTimezone,
        generalTexts.save,
      ];
      expect(shown.filter((text) => !html.includes(text))).toEqual([]);
    } finally {
      setLanguage("en");
    }
  });
});
