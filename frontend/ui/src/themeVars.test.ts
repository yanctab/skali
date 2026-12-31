/// <reference types="node" />
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { theme } from "./theme";
import { presets, themeVars } from "./themeVars";

const noImage = {
  "--theme-background-image": "none",
  "--theme-overlay": "transparent",
};
const plain = { background: "plain" as const, background_image: null, language: "en" };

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

  it("puts an image background under a hero-tinted overlay, with glass over the hero", () => {
    const stored = {
      hero: "#17402f",
      accent: null,
      primary: null,
      secondary: null,
      page: null,
      logo: null,
      language: "en",
      background: "image" as const,
      background_image: "/api/images/background?v=1",
    };
    expect(themeVars(stored, theme.colors)).toMatchObject({
      "--theme-background-image": 'url("/api/images/background?v=1")',
      "--theme-overlay": "color-mix(in srgb, #17402f 70%, transparent)",
      "--theme-glass-under": "color-mix(in srgb, #17402f 48%, transparent)",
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
      language: "en",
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
      "--theme-field": "color-mix(in srgb, #1c2430 42%, #f6f7f9)",
      "--theme-read-only": expect.any(String),
      "--theme-hero-glow": "color-mix(in srgb, #ff9f6e 18%, transparent)",
      "--theme-accent-glow": "color-mix(in srgb, #ff9f6e 45%, transparent)",
      "--theme-primary-tint": "color-mix(in srgb, #1f5f8b 10%, transparent)",
      "--theme-secondary-tint": "color-mix(in srgb, #1d7a74 10%, transparent)",
      "--theme-accent-tint": "color-mix(in srgb, #ff9f6e 10%, transparent)",
      "--theme-accent-pale":
        "color-mix(in srgb, #ff9f6e 10%, color-mix(in srgb, #f6f7f9 20%, #ffffff))",
      // Away from the text on the fill, which so only gets easier to read
      "--theme-primary-hover": "color-mix(in srgb, #1f5f8b 88%, #1d130d)",
      "--theme-secondary-hover": "color-mix(in srgb, #1d7a74 88%, #1d130d)",
      "--theme-accent-hover": "color-mix(in srgb, #ff9f6e 88%, #ffffff)",
      // Their contrast is checked in `darkMarks.test.ts`
      "--theme-primary-on-dark": expect.any(String),
      "--theme-secondary-on-dark": expect.any(String),
      "--theme-accent-on-dark": "#ff9f6e",
      "--theme-danger-on-dark": expect.any(String),
      // Their values are checked with the glass and shadows below
      "--theme-glass-top": expect.any(String),
      "--theme-glass-top-hover": expect.any(String),
      "--theme-glass-foot": expect.any(String),
      "--theme-glass-under": "transparent",
      "--theme-glass-line": expect.any(String),
      "--theme-glass-line-hover": expect.any(String),
      "--theme-glass-edge": expect.any(String),
      "--theme-shade-near": expect.any(String),
      "--theme-shade-far": expect.any(String),
      "--theme-glow-2": expect.any(String),
      "--theme-page-shade-near": expect.any(String),
      "--theme-page-shade-far": expect.any(String),
      ...noImage,
    });
  });
});

// The values are those of the approved design (PRD #568)
describe("the tiles' glass and shadows", () => {
  const roles = {
    accent: null,
    primary: null,
    secondary: null,
    page: null,
    logo: null,
    language: "en",
  };

  it("light the glass with a dark hero's text colour and shade it with the darkened hero", () => {
    const see = (colour: string, share: number) =>
      `color-mix(in srgb, ${colour} ${share}%, transparent)`;
    expect(themeVars(null, theme.colors)).toMatchObject({
      "--theme-glass-top": see("#ffffff", 14),
      "--theme-glass-top-hover": see("#ffffff", 21),
      "--theme-glass-foot": see("#ffffff", 4),
      "--theme-glass-under": "transparent",
      "--theme-glass-line": see("#ffffff", 20),
      "--theme-glass-line-hover": see("#ffffff", 34),
      "--theme-glass-edge": see("#ffffff", 24),
      "--theme-shade-near": see("color-mix(in srgb, #10344e 45%, #000)", 45),
      "--theme-shade-far": see("color-mix(in srgb, #10344e 45%, #000)", 75),
      "--theme-glow-2": see("#1d7a74", 24),
      "--theme-page-shade-near": see("color-mix(in srgb, #10344e 60%, #1c2430)", 10),
      "--theme-page-shade-far": see("color-mix(in srgb, #10344e 60%, #1c2430)", 26),
    });
  });

  it("frost a pale hero with white and shade it with the text colour", () => {
    const see = (colour: string, share: number) =>
      `color-mix(in srgb, ${colour} ${share}%, transparent)`;
    const stored = { ...roles, hero: "#f8f3ec", ...plain };
    expect(themeVars(stored, theme.colors)).toMatchObject({
      "--theme-glass-top": see("#ffffff", 62),
      "--theme-glass-top-hover": see("#ffffff", 80),
      "--theme-glass-foot": see("#ffffff", 28),
      "--theme-glass-line": see("#1c2430", 16),
      "--theme-glass-line-hover": see("#1c2430", 30),
      "--theme-glass-edge": see("#ffffff", 90),
      "--theme-shade-near": see("color-mix(in srgb, #1c2430 70%, #f8f3ec)", 25),
      "--theme-shade-far": see("color-mix(in srgb, #1c2430 70%, #f8f3ec)", 45),
    });
  });

  it("put the hero under the glass over an image background", () => {
    const stored = {
      ...roles,
      hero: "#17402f",
      background: "image" as const,
      background_image: "/api/images/background?v=1",
    };
    expect(themeVars(stored, theme.colors)["--theme-glass-under"]).toBe(
      "color-mix(in srgb, #17402f 48%, transparent)",
    );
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
    for (const { id, hero, primary, accent, secondary, page } of presets) {
      for (const colour of [hero, primary, accent, secondary]) {
        expect(readable(colour, ["#ffffff", "#1d130d"]), `${id} ${colour}`).toBe(true);
      }
      expect(readable(page, [theme.colors.text]), `${id} page`).toBe(true);
    }
  });

  // The accent is also text on the hero
  it("has an accent that reaches 4.5:1 on its hero", () => {
    for (const { id, hero, accent } of presets) {
      expect(contrast(accent, hero), id).toBeGreaterThanOrEqual(4.5);
    }
  });

  // A badge, say, puts the ink on the role's tint, which is darker than the page
  it("has inks that reach 4.5:1 on the page and on the role's tint", () => {
    for (const { id, ...colours } of presets) {
      const vars = themeVars({ ...colours, logo: null, ...plain }, theme.colors);
      for (const role of ["primary", "secondary", "accent"]) {
        const ink = vars[`--theme-${role}-ink`];
        const tint = onPage(vars[`--theme-${role}-tint`], colours.page);
        expect(contrast(ink, colours.page), `${id} ${role} on page`).toBeGreaterThanOrEqual(4.5);
        expect(contrast(ink, tint), `${id} ${role} on tint`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("offers wine", () => {
    expect(presets).toContainEqual({
      id: "wine",
      hero: "#641b29",
      primary: "#862638",
      accent: "#f2882b",
      secondary: "#2e5e4e",
      page: "#f8f3ec",
    });
  });
});

describe("the colours on a dark surface", () => {
  // An admin's own colours may be harder than the presets'
  it.each([
    { name: "pale hero", hero: theme.colors.page },
    { name: "loud accent", accent: "#ff00c8" },
    { name: "near-grey primary", primary: "#6b6f76", secondary: "#6e6a66" },
  ])("reach 4.5:1 on the strongest tint the marks use: $name", ({ name, ...colours }) => {
    const stored = { ...presets[0], ...colours, logo: null, ...plain };
    const vars = themeVars(stored, theme.colors);
    const hero = vars["--theme-hero"];
    const onTint = (ink: string, tint: string, share: number) => {
      const mixed = [1, 3, 5].map((at) => {
        const [over, under] = [tint, hero].map((hex) => parseInt(hex.slice(at, at + 2), 16));
        return Math.round((over * share + under * (100 - share)) / 100)
          .toString(16)
          .padStart(2, "0");
      });
      return contrast(ink, `#${mixed.join("")}`);
    };
    for (const role of ["primary", "secondary", "accent", "danger"]) {
      const ink = vars[`--theme-${role}-on-dark`];
      expect(onTint(ink, ink, 14), `${name} ${role}`).toBeGreaterThanOrEqual(4.5);
    }
    const onHero = vars["--theme-on-hero"];
    expect(onTint(onHero, onHero, 12), `${name} neutral`).toBeGreaterThanOrEqual(4.5);
  });
});

describe("a field that is read only", () => {
  const themes = [{ id: "default", ...theme.colors }, ...presets];

  /** What a `color-mix(in srgb, one share%, other)` shows as, `other` maybe a mix itself. */
  function shown(colour: string): string {
    const mixed = /^color-mix\(in srgb, (#\w{6}) (\d+)%, (.+)\)$/.exec(colour);
    if (!mixed) return colour;
    const [, one, share, other] = mixed as unknown as [string, string, string, string];
    const under = shown(other);
    const channels = [1, 3, 5].map((at) => {
      const [a, b] = [one, under].map((hex) => parseInt(hex.slice(at, at + 2), 16));
      return Math.round((a! * Number(share) + b! * (100 - Number(share))) / 100)
        .toString(16)
        .padStart(2, "0");
    });
    return `#${channels.join("")}`;
  }

  it.each(themes)("is grey beside a field to write in, and read: $id", ({ id, ...colours }) => {
    const vars = themeVars({ ...colours, logo: null, ...plain }, theme.colors);
    const [own, surface, text] = ["read-only", "surface", "muted"].map((name) =>
      shown(vars[`--theme-${name}`]!),
    );
    // Seen as another box than the one to write in, and its value still read
    expect(contrast(own!, surface!), id).toBeGreaterThanOrEqual(1.2);
    expect(contrast(text!, own!), id).toBeGreaterThanOrEqual(4.5);
  });
});

describe("the team colours", () => {
  // Fixed in the kit's tokens, so that a team keeps its colour whatever the theme
  const tokens = readFileSync(new URL("../../kit/src/tokens.css", import.meta.url), "utf8");
  const numbers = Array.from({ length: 16 }, (_, index) => index + 1);
  const named = (end = "") =>
    numbers.map(
      (number) => new RegExp(`--color-team-${number}${end}: ([^;]+);`).exec(tokens)?.[1] ?? "",
    );
  const [light, dark] = [named(), named("-on-dark")];
  const themes = [{ id: "default", ...theme.colors }, ...presets];

  it("are sixteen fixed colours, the same in every theme", () => {
    expect([...light, ...dark].every((colour) => /^#[0-9a-f]{6}$/.test(colour))).toBe(true);
    for (const { id, ...colours } of presets) {
      const vars = themeVars({ ...colours, logo: null, ...plain }, theme.colors);
      expect(
        Object.keys(vars).filter((name) => name.includes("team")),
        id,
      ).toEqual([]);
    }
  });

  it("are 16 apart on the light surfaces and on the dark one", () => {
    expect([new Set(light).size, new Set(dark).size]).toEqual([16, 16]);
  });

  // A dot is a part of the page that is to be seen, so 3:1 (WCAG 1.4.11)
  it.each(themes)("are seen at 3:1 on each surface of the theme: $id", ({ id, ...colours }) => {
    const vars = themeVars({ ...colours, logo: null, ...plain }, theme.colors);
    const page = vars["--theme-page"]!;
    const surfaces = [
      page,
      "#ffffff",
      ...["primary", "secondary", "accent"].map((role) =>
        onPage(vars[`--theme-${role}-tint`]!, page),
      ),
    ];
    for (const colour of light) {
      for (const surface of surfaces) {
        expect(contrast(colour, surface), `${id} ${colour} on ${surface}`).toBeGreaterThanOrEqual(
          3,
        );
      }
    }
    for (const colour of dark) {
      expect(
        contrast(colour, vars["--theme-hero"]!),
        `${id} ${colour} on the hero`,
      ).toBeGreaterThanOrEqual(3);
    }
  });
});
