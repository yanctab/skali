/// <reference types="node" />
import type { Theme } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { readFileSync } from "node:fs";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { shownColours } from "./themeDraft";
import { themeTexts } from "./texts/theme";
import { refusals, ThemePage, ThemeSample } from "./ThemePage";

const stored: Theme = {
  hero: null,
  accent: null,
  primary: null,
  secondary: null,
  page: null,
  logo: null,
  background: "plain",
  background_image: null,
  language: "en",
};

describe("the Theme page's sample", () => {
  const markup = renderToStaticMarkup(
    createElement(ThemeSample, { draft: shownColours(stored), stored }),
  );
  // The dark surface comes first, the light page after it
  const [dark, light] = markup.split("bg-page");

  it("shows buttons, cards and an eyebrow on the dark surface", () => {
    expect(dark).toContain("surface-dark panel-glow");
    expect(dark).toContain("bg-accent text-on-accent");
    expect(dark).toContain("border-current");
    expect(dark).toContain("Switched off");
    expect(dark).toContain("break-words text-accent");
  });

  it("shows buttons, panels, badges, a link and a form field on the light surface", () => {
    for (const look of [
      "break-words text-secondary-ink",
      "surface-light",
      "bg-secondary-tint",
      "bg-primary text-on-primary",
      "bg-danger",
      "group/arrow",
      "<input",
    ]) {
      expect(light).toContain(look);
    }
  });
});

describe("the Theme page in another language", () => {
  it("is written from its text files in the chosen language", () => {
    setLanguage("sv");
    try {
      const html =
        renderToStaticMarkup(createElement(ThemePage)) +
        renderToStaticMarkup(createElement(ThemeSample, { draft: shownColours(stored), stored })) +
        refusals.low_contrast_accent_on_hero();
      // The other texts come only after an answer from the server
      const shown = [
        themeTexts.title,
        themeTexts.lead,
        ...Object.entries(themeTexts)
          .filter(([name]) => name.startsWith("sample"))
          .map(([, text]) => text as string),
        themeTexts.lowContrastAccentOnHero(themeTexts.accent, themeTexts.hero),
      ];
      expect(shown.filter((text) => !html.includes(text))).toEqual([]);
    } finally {
      setLanguage("en");
    }
  });
});

describe("the Theme page's refusals", () => {
  it("names both colours when the accent is hard to read on the hero", () => {
    expect(refusals.low_contrast_accent_on_hero()).toMatch(/Accent.*Dark surface \(hero\)/);
  });
});

describe("the Theme page at phone width", () => {
  // The page draws its panels only once the theme has loaded, so its source is read
  const source = readFileSync(new URL("./ThemePage.tsx", import.meta.url), "utf8");

  it("lets the image panels be narrower than their file inputs", () => {
    // Without a column of its own, a grid is as wide as the widest thing in it
    expect(source).toMatch(/grid grid-cols-1 [^"]*md:grid-cols-2/);
  });
});
