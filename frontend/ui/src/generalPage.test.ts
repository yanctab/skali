import { ApiError, type Settings } from "@skali/client";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { GeneralSettingsView, saveTimezone } from "./GeneralPage";

const settings: Settings = { timezone: "Europe/Stockholm" };

const nothing = () => undefined;

const view = (written = settings.timezone, refusal: string | null = null) =>
  renderToStaticMarkup(
    createElement(GeneralSettingsView, {
      written,
      refusal,
      now: new Date("2026-12-26T13:05:00Z"),
      onWrite: nothing,
      waiting: false,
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

  it("offers every tz name to search, UTC too", () => {
    expect(view()).toMatch(/<input[^>]*list="[^"]+"[\s\S]*<option value="Pacific\/Auckland">/);
    expect(view()).toContain('<option value="UTC">');
  });

  it("saves the chosen zone with the button", async () => {
    expect(view()).toMatch(/<button type="submit"[^>]*><span>Save<\/span><\/button>/);

    const sent: Settings[] = [];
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
});
