import { texts } from "@skali/kit/language";
import { afterEach, describe, expect, it, vi } from "vitest";
import { themeFirst } from "./themeFirst";

describe("the start", () => {
  const stored = {
    hero: "#17402f",
    accent: null,
    primary: null,
    secondary: null,
    page: null,
    logo: null,
    background: "plain" as const,
    background_image: null,
    language: "sv",
  };
  const text = texts({ en: { save: "Save" }, sv: { save: "Spara" } });

  /** What has happened by the time the app is loaded, and what it draws with. */
  async function start(load: () => Promise<typeof stored>, stated: string) {
    // As in a browser, where a text asked for too early is an error
    const root = { lang: stated };
    vi.stubGlobal("document", { documentElement: root });
    const seen: unknown[] = [];
    await themeFirst(
      root,
      load,
      (theme) => seen.push(theme),
      () => {
        seen.push(root.lang);
        return Promise.resolve({ draw: () => seen.push(text.save) });
      },
    );
    return seen;
  }
  afterEach(() => vi.unstubAllGlobals());

  it("puts the theme and the language on the page before the app is loaded", async () => {
    expect(await start(() => Promise.resolve(stored), "en")).toEqual([stored, "sv", "Spara"]);
  });

  it("uses the start page's language and the default theme without the server", async () => {
    const offline = () => Promise.reject(new Error("offline"));
    expect(await start(offline, "sv")).toEqual([null, "sv", "Spara"]);
  });
});
