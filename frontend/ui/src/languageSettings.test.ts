import { ApiError, type SettingsChange } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { LanguageView, saveLanguage } from "./LanguageSettings";

const nothing = () => undefined;

const view = (refusal: string | null = null) =>
  renderToStaticMarkup(
    createElement(LanguageView, {
      chosen: "sv",
      refusal,
      waiting: false,
      onChoose: nothing,
      onSave: nothing,
    }),
  );

describe("the language field", () => {
  it.each(["en", "sv"])("lists each language by its own name, in %s", (language) => {
    setLanguage(language);
    try {
      expect(view()).toMatch(
        /<select[^>]*><option value="en">English<\/option><option value="sv" selected="">Svenska<\/option><\/select>/,
      );
    } finally {
      setLanguage("en");
    }
  });

  it("saves the chosen language and then reloads the page", async () => {
    const done: unknown[] = [];
    await saveLanguage(
      async (change: SettingsChange) => void done.push(change),
      "sv",
      () => done.push("reload"),
    );
    expect(done).toEqual([{ language: "sv" }, "reload"]);
  });

  it.each([
    [new ApiError(422, "language_unknown"), "That language is not known."],
    [new TypeError("Failed to fetch"), "Could not save the language. Try again."],
  ])("explains a save that did not happen, without a reload", async (error, explained) => {
    let reloads = 0;
    const refusal = await saveLanguage(
      () => Promise.reject(error),
      "sv",
      () => reloads++,
    );
    expect(view(refusal)).toContain(explained);
    expect(reloads).toBe(0);
  });
});
