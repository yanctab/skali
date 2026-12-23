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
  it("derives the text colours and ink shades from the chosen colours", () => {
    const chosen = {
      hero: "#ffffff",
      accent: "#43204f",
      primary: "#f5cf5b",
      secondary: "#9b2d40",
      page: "#f8f3ec",
      logo: null,
      ...plain,
    };
    expect(themeVars(chosen, theme.colors)).toMatchObject({
      "--theme-hero": "#ffffff",
      "--theme-on-hero": "#1d130d",
      "--theme-accent": "#43204f",
      "--theme-on-accent": "#ffffff",
      "--theme-primary": "#f5cf5b",
      "--theme-on-primary": "#1d130d",
      "--theme-secondary": "#9b2d40",
      "--theme-on-secondary": "#ffffff",
      "--theme-page": "#f8f3ec",
      "--theme-primary-ink": expect.any(String),
      "--theme-secondary-ink": "#9b2d40",
      "--theme-accent-ink": "#43204f",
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
      "--theme-primary": "#1f5f8b",
      "--theme-on-primary": "#ffffff",
      "--theme-secondary": "#1d7a74",
      "--theme-on-secondary": "#ffffff",
      "--theme-page": "#f6f7f9",
      "--theme-primary-ink": "#1f5f8b",
      "--theme-secondary-ink": "#13746e",
      "--theme-accent-ink": expect.any(String),
      "--theme-surface": "color-mix(in srgb, #f6f7f9 20%, #ffffff)",
      "--theme-border": "color-mix(in srgb, #1c2430 18%, #f6f7f9)",
      "--theme-muted": "color-mix(in srgb, #1c2430 75%, #f6f7f9)",
      "--theme-hero-glow": "color-mix(in srgb, #ff9f6e 18%, transparent)",
      "--theme-accent-glow": "color-mix(in srgb, #ff9f6e 45%, transparent)",
      "--theme-primary-tint": "color-mix(in srgb, #1f5f8b 10%, transparent)",
      "--theme-secondary-tint": "color-mix(in srgb, #1d7a74 10%, transparent)",
      "--theme-accent-tint": "color-mix(in srgb, #ff9f6e 10%, transparent)",
      // Away from the text on the fill, which so only gets easier to read
      "--theme-primary-hover": "color-mix(in srgb, #1f5f8b 88%, #1d130d)",
      "--theme-secondary-hover": "color-mix(in srgb, #1d7a74 88%, #1d130d)",
      "--theme-accent-hover": "color-mix(in srgb, #ff9f6e 88%, #ffffff)",
      // Their contrast is checked in `darkMarks.test.ts`
      "--theme-primary-on-dark": expect.any(String),
      "--theme-secondary-on-dark": expect.any(String),
      "--theme-accent-on-dark": "#ff9f6e",
      "--theme-danger-on-dark": expect.any(String),
      ...noImage,
    });
  });
});

/** The contrast of two `#rrggbb` colours, as WCAG defines it. */
function contrast(a: string, b: string): number {
  const luminance = (colour: string) => {
    const [r, g, bl] = [1, 3, 5].map((from) => {
      const value = parseInt(colour.slice(from, from + 2), 16) / 255;
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

describe("ink shades", () => {
  it("reach 4.5:1 on the page, also for a bright yellow secondary", () => {
    const stored = {
      hero: null,
      accent: null,
      primary: null,
      secondary: "#f5cf5b",
      page: "#f8f3ec",
      logo: null,
      ...plain,
    };
    const vars = themeVars(stored, theme.colors);
    for (const role of ["primary", "secondary", "accent"]) {
      expect(contrast(vars[`--theme-${role}-ink`], "#f8f3ec")).toBeGreaterThanOrEqual(4.5);
    }
    // A colour that can be read as it is stays as it is
    expect(vars["--theme-primary-ink"]).toBe(theme.colors.primary);
  });
});

/**
 * What a tint looks like on the page: the colour, see-through, laid over it. A
 * browser may paint it a level darker than the exact mix, so this is that much
 * darker.
 */
function onPage(tint: string, page: string): string {
  const [, colour, share] = /^color-mix\(in srgb, (#\w{6}) (\d+)%, transparent\)$/.exec(tint)!;
  const channel = (from: number) => {
    const [over, under] = [colour, page].map((hex) => parseInt(hex.slice(from, from + 2), 16));
    const exact = (over * Number(share) + under * (100 - Number(share))) / 100;
    return Math.max(0, Math.floor(exact) - 1)
      .toString(16)
      .padStart(2, "0");
  };
  return `#${channel(1)}${channel(3)}${channel(5)}`;
}

describe("theme presets", () => {
  // The server's rules, see `theme.rs`
  it("gives all five roles, each readable", () => {
    const readable = (colour: string, texts: string[]) =>
      /^#[0-9a-f]{6}$/.test(colour) && texts.some((text) => contrast(colour, text) >= 4.5);
    for (const { name, hero, primary, accent, secondary, page } of presets) {
      for (const colour of [hero, primary, accent, secondary]) {
        expect(readable(colour, ["#ffffff", "#1d130d"]), `${name} ${colour}`).toBe(true);
      }
      expect(readable(page, [theme.colors.text]), `${name} page`).toBe(true);
    }
  });

  // The accent is also text on the hero
  it("has an accent that reaches 4.5:1 on its hero", () => {
    for (const { name, hero, accent } of presets) {
      expect(contrast(accent, hero), name).toBeGreaterThanOrEqual(4.5);
    }
  });

  // A badge, say, puts the ink on the role's tint, which is darker than the page
  it("has inks that reach 4.5:1 on the page and on the role's tint", () => {
    for (const { name, ...colours } of presets) {
      const vars = themeVars({ ...colours, logo: null, ...plain }, theme.colors);
      for (const role of ["primary", "secondary", "accent"]) {
        const ink = vars[`--theme-${role}-ink`];
        const tint = onPage(vars[`--theme-${role}-tint`], colours.page);
        expect(contrast(ink, colours.page), `${name} ${role} on page`).toBeGreaterThanOrEqual(4.5);
        expect(contrast(ink, tint), `${name} ${role} on tint`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("offers wine", () => {
    expect(presets).toContainEqual({
      name: "Wine",
      hero: "#641b29",
      primary: "#862638",
      accent: "#f2882b",
      secondary: "#2e5e4e",
      page: "#f8f3ec",
    });
  });
});
