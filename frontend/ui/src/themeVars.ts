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
  | "page"
  | "text"
  | "danger",
  string
>;

/** Where to start from; every colour can then be changed. Blue is skali's default. */
export const presets = [
  {
    id: "blue" as const,
    hero: "#10344e",
    primary: "#1f5f8b",
    accent: "#ff9f6e",
    secondary: "#1d7a74",
    page: "#f6f7f9",
  },
  {
    id: "green" as const,
    hero: "#17402f",
    primary: "#216349",
    accent: "#f5cf5b",
    secondary: "#7c6318",
    page: "#f4f7f4",
  },
  {
    id: "plum" as const,
    hero: "#43204f",
    primary: "#6f3482",
    accent: "#ffa3b5",
    secondary: "#a33c68",
    page: "#f8f6f9",
  },
  {
    id: "wine" as const,
    hero: "#641b29",
    primary: "#862638",
    accent: "#f2882b",
    secondary: "#2e5e4e",
    page: "#f8f3ec",
  },
];

// The server refuses a colour that neither reaches 4.5:1 on, see `theme.rs`
const light = "#ffffff";
const dark = "#1d130d";

/** The light an sRGB channel from 0 to 1 gives. */
function linear(value: number): number {
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

/** The linear red, green and blue of a `#rrggbb` colour. */
function channels(colour: string): [number, number, number] {
  const channel = (from: number) => linear(parseInt(colour.slice(from, from + 2), 16) / 255);
  return [channel(1), channel(3), channel(5)];
}

/** How much easier one `#rrggbb` colour is to see than another, as WCAG defines it. */
function contrast(one: string, other: string): number {
  const luminance = (colour: string) => {
    const [r, g, b] = channels(colour);
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const [high, low] = [luminance(one), luminance(other)].sort((a, b) => b - a);
  return (high + 0.05) / (low + 0.05);
}

/** The text colour that is easier to read on the colour. */
function textOn(colour: string): string {
  return contrast(colour, light) >= contrast(colour, dark) ? light : dark;
}

/** A `#rrggbb` colour in OKLCH: lightness, chroma and hue (in radians). */
function toOklch(colour: string): [number, number, number] {
  const [r, g, b] = channels(colour);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const lightness = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const greenRed = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const blueYellow = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [lightness, Math.hypot(greenRed, blueYellow), Math.atan2(blueYellow, greenRed)];
}

/** The `#rrggbb` colour of an OKLCH one, cut to what sRGB can show. */
function fromOklch(lightness: number, chroma: number, hue: number): string {
  const a = chroma * Math.cos(hue);
  const b = chroma * Math.sin(hue);
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const channel = (value: number) => {
    const cut = Math.min(1, Math.max(0, value));
    const encoded = cut <= 0.0031308 ? cut * 12.92 : 1.055 * cut ** (1 / 2.4) - 0.055;
    return Math.round(encoded * 255)
      .toString(16)
      .padStart(2, "0");
  };
  return `#${channel(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s)}${channel(
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
  )}${channel(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s)}`;
}

/** How much of a role there is in its tint, in per cent. */
const tintShare = 10;

/**
 * The `#rrggbb` colour the role's tint shows as on the page, which it lets
 * through. A browser may paint it a level darker than the exact mix, so this is
 * that much darker.
 */
function tintOn(colour: string, page: string): string {
  const channel = (from: number) => {
    const [over, under] = [colour, page].map((hex) => parseInt(hex.slice(from, from + 2), 16));
    const exact = (over * tintShare + under * (100 - tintShare)) / 100;
    return Math.max(0, Math.floor(exact) - 1)
      .toString(16)
      .padStart(2, "0");
  };
  return `#${channel(1)}${channel(3)}${channel(5)}`;
}

/**
 * The colour as coloured text: darkened, its hue kept, only as far as it takes
 * to reach 4.5:1 both on the page and on the role's tint over the page. The page
 * is light, so black at the latest does.
 */
function ink(colour: string, page: string): string {
  const backgrounds = [page, tintOn(colour, page)];
  const [from, chroma, hue] = toOklch(colour);
  let shade = colour;
  for (
    let lightness = from;
    backgrounds.some((background) => contrast(shade, background) < 4.5) && lightness > 0;
  ) {
    lightness -= 0.005;
    shade = fromOklch(lightness, chroma, hue);
  }
  return shade;
}

/** `share` per cent of a colour in another, which may be `transparent`. */
function mix(colour: string, share: number, other = "transparent"): string {
  return `color-mix(in srgb, ${colour} ${share}%, ${other})`;
}

/**
 * What a role gives besides itself: its ink on the page and the tint, the tint
 * under what is hovered or marked in the role, and the fill of a hovered button.
 */
function shades(role: string, colour: string, on: string, page: string) {
  return {
    [`--theme-${role}-ink`]: ink(colour, page),
    [`--theme-${role}-tint`]: mix(colour, tintShare),
    // Away from the text on the fill, which so only gets easier to read
    [`--theme-${role}-hover`]: mix(colour, 88, on === light ? dark : light),
  };
}

/** One `#rrggbb` colour with `share` of another painted over it, from 0 to 1. */
function over(colour: string, share: number, under: string): string {
  const channel = (from: number) => {
    const [top, bottom] = [colour, under].map((c) => parseInt(c.slice(from, from + 2), 16));
    return Math.round(top * share + bottom * (1 - share))
      .toString(16)
      .padStart(2, "0");
  };
  return `#${channel(1)}${channel(3)}${channel(5)}`;
}

/**
 * Each role as coloured text on the hero, for the kit's `on="dark"` looks: the
 * hero's text colour is mixed into it only as far as it takes to reach 4.5:1 on
 * a 14% tint of itself over the hero, the strongest the kit uses, and so on the
 * fainter ones and on the bare hero too.
 */
function onDarkShades(roles: Record<string, string>, hero: string, onHero: string) {
  // A little over 4.5: a browser rounds the see-through tint its own way
  const painted = 4.55;
  return Object.fromEntries(
    Object.entries(roles).map(([role, colour]) => {
      let shade = colour;
      for (let step = 1; step <= 50 && contrast(shade, over(shade, 0.14, hero)) < painted; step++) {
        shade = over(onHero, step / 50, colour);
      }
      return [`--theme-${role}-on-dark`, shade];
    }),
  );
}

/**
 * What keeps the panel readable over a photo: the photo lies under a veil of
 * the hero colour (the tiles and notes have the hero under them besides).
 */
function backdrop(stored: Theme | null, hero: string) {
  const image = backgroundImage(stored);
  return {
    "--theme-background-image": image ? `url("${image}")` : "none",
    "--theme-overlay": image ? mix(hero, 70) : "transparent",
  };
}

/**
 * The colours of the tiles' glass and of the shadows, derived like the rest: the
 * hero's text colour lights the glass, and the hero darkened (or, on a pale
 * hero, the text colour) shades it. A shadow is never grey.
 */
function glass(hero: string, onHero: string, secondary: string, text: string, image: boolean) {
  // On a dark hero its light text colour lights the glass; on a pale one, frosted white does
  const pale = onHero !== light;
  const shade = pale ? mix(text, 70, hero) : mix(hero, 45, "#000");
  const lit = pale
    ? {
        top: mix(light, 62),
        topHover: mix(light, 80),
        foot: mix(light, 28),
        line: mix(text, 16),
        lineHover: mix(text, 30),
        edge: mix(light, 90),
      }
    : {
        top: mix(onHero, 14),
        topHover: mix(onHero, 21),
        foot: mix(onHero, 4),
        line: mix(onHero, 20),
        lineHover: mix(onHero, 34),
        edge: mix(onHero, 24),
      };
  const pageShade = mix(hero, 60, text);
  return {
    "--theme-glass-top": lit.top,
    "--theme-glass-top-hover": lit.topHover,
    "--theme-glass-foot": lit.foot,
    // Over a photo the glass needs the hero under it to stay readable
    "--theme-glass-under": image ? mix(hero, 48) : "transparent",
    "--theme-glass-line": lit.line,
    "--theme-glass-line-hover": lit.lineHover,
    "--theme-glass-edge": lit.edge,
    "--theme-shade-near": mix(shade, pale ? 25 : 45),
    "--theme-shade-far": mix(shade, pale ? 45 : 75),
    // A second glow, so that the glass has something behind it on a plain background
    "--theme-glow-2": mix(secondary, 24),
    "--theme-page-shade-near": mix(pageShade, 10),
    "--theme-page-shade-far": mix(pageShade, 26),
  };
}

/** The image behind the dark surface, if the theme has one. */
function backgroundImage(stored: Theme | null): string | null {
  return stored?.background === "image" ? stored.background_image : null;
}

/**
 * The five roles of the stored theme and every colour derived from them.
 * Colours and background only: the fonts stay as skali ships them.
 */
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
  const page = stored?.page ?? defaults.page;
  // Cards and forms: almost white, with a little of the page in it
  const surface = mix(page, 20, light);
  return {
    "--theme-hero": hero,
    "--theme-on-hero": onHero,
    "--theme-accent": accent,
    "--theme-on-accent": onAccent,
    "--theme-primary": primary,
    "--theme-on-primary": onPrimary,
    "--theme-secondary": secondary,
    "--theme-on-secondary": onSecondary,
    "--theme-page": page,
    "--theme-surface": surface,
    "--theme-border": mix(defaults.text, 18, page),
    "--theme-muted": mix(defaults.text, 75, page),
    // The edge of a box to write in: it has to be seen better than a border
    "--theme-field": mix(defaults.text, 42, page),
    // Under a value that cannot be written over: grey where a box to write in is white
    "--theme-read-only": mix(defaults.text, 8, page),
    // Glows and tints carry no text, so their contrast is not checked
    "--theme-hero-glow": mix(accent, 18),
    "--theme-accent-glow": mix(accent, 45),
    ...shades("primary", primary, onPrimary, page),
    ...shades("secondary", secondary, onSecondary, page),
    ...shades("accent", accent, onAccent, page),
    // The accent's tint as it shows on the surface, but hiding what is under it
    "--theme-accent-pale": mix(accent, tintShare, surface),
    ...onDarkShades({ primary, secondary, accent, danger: defaults.danger }, hero, onHero),
    ...backdrop(stored, hero),
    ...glass(hero, onHero, secondary, defaults.text, Boolean(backgroundImage(stored))),
  };
}
