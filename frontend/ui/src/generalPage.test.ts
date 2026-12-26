import type { Settings } from "@skali/client";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { GeneralSettingsView } from "./GeneralPage";

const settings: Settings = { timezone: "Europe/Stockholm" };

const nothing = () => undefined;

const view = (written = settings.timezone) =>
  renderToStaticMarkup(
    createElement(GeneralSettingsView, {
      written,
      now: new Date("2026-12-26T13:05:00Z"),
      onWrite: nothing,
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
});
