import type { Theme } from "@skali/client";
import { ArrowLink, Badge, IconChip } from "@skali/kit";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { theme } from "./theme";
import { presets, themeVars } from "./themeVars";

/** The red, green and blue of a `#rrggbb` colour, from 0 to 255. */
const rgb = (colour: string) => [1, 3, 5].map((at) => parseInt(colour.slice(at, at + 2), 16));

/** The contrast of two colours, as WCAG defines it. */
function contrast(one: number[], other: number[]): number {
  const luminance = (colour: number[]) => {
    const [r, g, b] = colour.map((channel) => {
      const value = channel / 255;
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const [high, low] = [luminance(one), luminance(other)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

const dark = [
  h(ArrowLink, { href: "/", on: "dark" }, "x"),
  ...(["neutral", "primary", "secondary", "accent", "danger"] as const).map((tone) =>
    h(Badge, { tone, on: "dark", children: "x" }),
  ),
  ...(["primary", "secondary", "accent"] as const).map((tone) =>
    h(IconChip, { tone, on: "dark", children: "x" }),
  ),
];

// An admin's own colours may be harder than the presets'
const hard = [
  { name: "pale hero", hero: theme.colors.page },
  { name: "loud accent", accent: "#ff00c8" },
  { name: "near-grey primary", primary: "#6b6f76", secondary: "#6e6a66" },
];
const palettes = [...presets, ...hard.map((colours) => ({ ...presets[0], ...colours }))];

describe("the marks on a dark surface", () => {
  it.each(palettes)("reach 4.5:1 on the hero, and on their tint on it: $name", (preset) => {
    const stored = { ...preset, logo: null, background: "plain", background_image: null };
    const vars = themeVars(stored as Theme, theme.colors);
    const colour = (name: string) => rgb(vars[`--theme-${name}`]);
    const hero = colour("hero");

    for (const element of dark as ReactElement[]) {
      const markup = renderToStaticMarkup(element);
      const classes = /class="([^"]*)"/.exec(markup)![1].split(" ");
      // The colour of the text at rest: `text-…` without a variant before it
      const [, ink] = /^text-(on-hero|[a-z]+-on-dark)$/.exec(
        classes.find((one) => /^text-(on-|primary|secondary|accent|danger|text)/.test(one))!,
      )!;
      expect(contrast(colour(ink), hero), markup).toBeGreaterThanOrEqual(4.5);
      // The fill under it, at rest or under the pointer
      const [, tint, share] = /(?:^| )(?:hover:)?bg-([a-z-]+)\/(\d+)/.exec(classes.join(" "))!;
      const under = colour(tint).map((c, i) => (c * +share + hero[i] * (100 - +share)) / 100);
      expect(contrast(colour(ink), under), markup).toBeGreaterThanOrEqual(4.5);
    }
  });
});
