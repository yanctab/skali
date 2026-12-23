import { describe, expect, it } from "vitest";
import { theme } from "./theme";
import { presets, themeVars } from "./themeVars";

// `initial` lets the styles fall back to the fill they have without an image
const noImage = {
  "--theme-background-image": "none",
  "--theme-overlay": "transparent",
  "--theme-tile-fill": "initial",
  "--theme-tile-fill-hover": "initial",
};
const plain = { background: "plain" as const, background_image: null };

describe("theme variables", () => {
  it("derives the text colours and the glow from the chosen colours", () => {
    const chosen = {
      hero: "#ffffff",
      accent: "#43204f",
      primary: "#f5cf5b",
      secondary: "#9b2d40",
      page: "#f8f3ec",
      logo: null,
      ...plain,
    };
    expect(themeVars(chosen, theme.colors)).toEqual({
      "--theme-hero": "#ffffff",
      "--theme-on-hero": "#1d130d",
      "--theme-accent": "#43204f",
      "--theme-on-accent": "#ffffff",
      "--theme-glow": "#43204f2e",
      "--theme-primary": "#f5cf5b",
      "--theme-on-primary": "#1d130d",
      "--theme-secondary": "#9b2d40",
      "--theme-on-secondary": "#ffffff",
      "--theme-page": "#f8f3ec",
      ...noImage,
    });
  });

  it("puts an image background under a hero-tinted overlay, with see-through tiles", () => {
    const stored = {
      hero: "#17402f",
      accent: null,
      primary: null,
      secondary: null,
      page: null,
      logo: null,
      background: "image" as const,
      background_image: "/api/images/background?v=1",
    };
    expect(themeVars(stored, theme.colors)).toMatchObject({
      "--theme-background-image": 'url("/api/images/background?v=1")',
      "--theme-overlay": "color-mix(in srgb, #17402f 70%, transparent)",
      "--theme-tile-fill": "color-mix(in srgb, #17402f 60%, transparent)",
      "--theme-tile-fill-hover":
        "color-mix(in srgb, color-mix(in srgb, #17402f, #ffffff 12%) 75%, transparent)",
    });
  });

  it("shows no image with a plain background, though one is uploaded", () => {
    const stored = {
      hero: null,
      accent: null,
      primary: null,
      secondary: null,
      page: null,
      logo: null,
      background: "plain" as const,
      background_image: "/api/images/background?v=1",
    };
    expect(themeVars(stored, theme.colors)).toMatchObject(noImage);
  });

  // Colours and background only, so the fonts are left alone
  it("gives the compiled defaults, and no fonts, without a stored theme", () => {
    expect(themeVars(null, theme.colors)).toEqual({
      "--theme-hero": "#10344e",
      "--theme-on-hero": "#ffffff",
      "--theme-accent": "#ff9f6e",
      "--theme-on-accent": "#1d130d",
      "--theme-glow": "#ff9f6e2e",
      "--theme-primary": "#1f5f8b",
      "--theme-on-primary": "#ffffff",
      "--theme-secondary": "#1d7a74",
      "--theme-on-secondary": "#ffffff",
      "--theme-page": "#f6f7f9",
      ...noImage,
    });
  });
});

describe("theme presets", () => {
  it("offers blue, green and plum", () => {
    expect(presets).toEqual([
      { name: "Blue", hero: "#10344e", accent: "#ff9f6e" },
      { name: "Green", hero: "#17402f", accent: "#f5cf5b" },
      { name: "Plum", hero: "#43204f", accent: "#ffa3b5" },
    ]);
  });
});
