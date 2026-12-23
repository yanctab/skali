// From the stored theme to the CSS variables the styles read. Pure, so that the
// preview shows a choice exactly as the panel will have it.

import type { Theme } from "@skali/client";

/** The colours of `theme.ts` that an admin's theme may replace. */
export type ThemeDefaults = Record<
  | "hero"
  | "onHero"
  | "accent"
  | "onAccent"
  | "primary"
  | "onPrimary"
  | "secondary"
  | "onSecondary"
  | "page",
  string
>;

/** Where to start from; every colour can then be changed. Blue is skali's default. */
export const presets = [
  {
    name: "Blue",
    hero: "#10344e",
    primary: "#1f5f8b",
    accent: "#ff9f6e",
    secondary: "#1d7a74",
    page: "#f6f7f9",
  },
  {
    name: "Green",
    hero: "#17402f",
    primary: "#216349",
    accent: "#f5cf5b",
    secondary: "#7c6318",
    page: "#f4f7f4",
  },
  {
    name: "Plum",
    hero: "#43204f",
    primary: "#6f3482",
    accent: "#ffa3b5",
    secondary: "#a33c68",
    page: "#f8f6f9",
  },
  {
    name: "Wine",
    hero: "#6e1e2d",
    primary: "#862638",
    accent: "#f2882b",
    secondary: "#9b2d40",
    page: "#f8f3ec",
  },
];

// The server refuses a colour that neither reaches 4.5:1 on, see `theme.rs`
const light = "#ffffff";
const dark = "#1d130d";

/** The relative luminance of a `#rrggbb` colour, as WCAG defines it. */
function luminance(colour: string): number {
  const channel = (from: number) => {
    const value = parseInt(colour.slice(from, from + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
}

/** The text colour that is easier to read on the colour. */
function textOn(colour: string): string {
  const contrast = (text: string) => {
    const [high, low] = [luminance(colour), luminance(text)].sort((a, b) => b - a);
    return (high + 0.05) / (low + 0.05);
  };
  return contrast(light) >= contrast(dark) ? light : dark;
}

/**
 * What keeps the panel readable over a photo: the photo lies under a veil of
 * the hero colour, and the tiles are filled with it. With a plain background,
 * `initial` leaves the styles with the fills they have of their own.
 */
function backdrop(stored: Theme | null, hero: string, onHero: string) {
  const image = stored?.background === "image" ? stored.background_image : null;
  const veil = (colour: string, share: number) =>
    `color-mix(in srgb, ${colour} ${share}%, transparent)`;
  return {
    "--theme-background-image": image ? `url("${image}")` : "none",
    "--theme-overlay": image ? veil(hero, 70) : "transparent",
    "--theme-tile-fill": image ? veil(hero, 60) : "initial",
    "--theme-tile-fill-hover": image
      ? veil(`color-mix(in srgb, ${hero}, ${onHero} 12%)`, 75)
      : "initial",
  };
}

/** Colours and background only: the fonts stay as skali ships them. */
export function themeVars(stored: Theme | null, defaults: ThemeDefaults): Record<string, string> {
  const pair = (chosen: string | null | undefined, colour: string, on: string) =>
    chosen ? [chosen, textOn(chosen)] : [colour, on];
  const [hero, onHero] = pair(stored?.hero, defaults.hero, defaults.onHero);
  const [accent, onAccent] = pair(stored?.accent, defaults.accent, defaults.onAccent);
  const [primary, onPrimary] = pair(stored?.primary, defaults.primary, defaults.onPrimary);
  const [secondary, onSecondary] = pair(
    stored?.secondary,
    defaults.secondary,
    defaults.onSecondary,
  );
  return {
    "--theme-hero": hero,
    "--theme-on-hero": onHero,
    "--theme-accent": accent,
    "--theme-on-accent": onAccent,
    // The accent at 18%
    "--theme-glow": `${accent}2e`,
    "--theme-primary": primary,
    "--theme-on-primary": onPrimary,
    "--theme-secondary": secondary,
    "--theme-on-secondary": onSecondary,
    "--theme-page": stored?.page ?? defaults.page,
    ...backdrop(stored, hero, onHero),
  };
}
