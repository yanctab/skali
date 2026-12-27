import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// Which language is chosen is kept by the module: each test starts from none
let kit: typeof import("./language");
beforeEach(async () => {
  vi.resetModules();
  kit = await import("./language");
});
afterEach(() => vi.unstubAllGlobals());

const files = {
  en: { save: "Save", left: (count: number) => `${count} left` },
  sv: { save: "Spara", left: (count: number) => `${count} kvar` },
};

describe("texts", () => {
  it("gives the text of the chosen language", () => {
    const text = kit.texts(files);
    kit.setLanguage("sv");
    expect([text.save, text.left(2)]).toEqual(["Spara", "2 kvar"]);
  });

  it("gives English for a text that a further language lacks", () => {
    const text = kit.texts({ ...files, de: { save: "Speichern" } });
    kit.setLanguage("de");
    expect([text.save, text.left(2)]).toEqual(["Speichern", "2 left"]);
  });

  it("stops when a page asks for a text before the language is known", () => {
    vi.stubGlobal("document", {});
    const text = kit.texts(files);
    expect(() => text.save).toThrow('the text "save" was asked for before the language was set');
  });

  it("is English outside a browser", () => {
    expect(kit.texts(files).save).toBe("Save");
  });

  it("takes a language it does not know as English", () => {
    expect([kit.knownLanguage("sv"), kit.knownLanguage("xx")]).toEqual(["sv", "en"]);
  });
});

describe("oneLanguageTexts", () => {
  it("shows the one language whatever the setting is", () => {
    const text = kit.oneLanguageTexts({ save: "Speichern" });
    const shown = ["en", "sv"].map((code) => {
      kit.setLanguage(code);
      return text.save;
    });
    expect(shown).toEqual(["Speichern", "Speichern"]);
  });
});
