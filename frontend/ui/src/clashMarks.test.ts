import type { Theme } from "@skali/client";
import { ClashMark, TimeGrid } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { theme } from "./theme";
import { presets, themeVars } from "./themeVars";

/** Red, green and blue from 0 to 255, and how much of what is under is covered, from 0 to 1. */
type Paint = [number, number, number, number];

/** One paint over another, which covers all. */
const over = ([r, g, b, a]: Paint, under: Paint): Paint => [
  r * a + under[0] * (1 - a),
  g * a + under[1] * (1 - a),
  b * a + under[2] * (1 - a),
  1,
];

/** A theme's colour: `#rrggbb`, or a `color-mix` of two, one of them perhaps `transparent`. */
function paint(colour: string): Paint {
  if (colour === "transparent") return [0, 0, 0, 0];
  const mixed = /^color-mix\(in srgb, (#\w{6}|color-mix\(.+\)) (\d+)%, (.+)\)$/.exec(colour);
  if (!mixed) {
    const [r, g, b] = [1, 3, 5].map((at) => parseInt(colour.slice(at, at + 2), 16));
    return [r!, g!, b!, 1];
  }
  const share = Number(mixed[2]) / 100;
  const [first, second] = [paint(mixed[1]!), paint(mixed[3]!)];
  const alpha = first[3] * share + second[3] * (1 - share);
  const channel = (at: 0 | 1 | 2) =>
    (first[at] * first[3] * share + second[at] * second[3] * (1 - share)) / alpha;
  return [channel(0), channel(1), channel(2), alpha];
}

/** The contrast of two colours, as WCAG defines it. */
function contrast(one: Paint, other: Paint): number {
  const luminance = (colour: Paint) => {
    const [r, g, b] = colour.slice(0, 3).map((channel) => {
      const value = channel / 255;
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
  };
  const [high, low] = [luminance(one), luminance(other)].sort((x, y) => y - x);
  return (high! + 0.05) / (low! + 0.05);
}

/** The fill of an event's card in a day or a week, as the kit's class for it. */
const cardFill = (tone: "primary" | "secondary" | "accent" | "neutral") => {
  const box = /rounded-field border-l-3[^"]*/.exec(
    renderToStaticMarkup(
      h(TimeGrid, {
        days: ["2027-08-16"],
        events: [
          {
            id: 1,
            title: "x",
            startsAt: "2027-08-16T18:00:00+02:00",
            endsAt: "2027-08-16T19:00:00+02:00",
            allDay: false,
            kind: "x",
            tone,
          },
        ],
      }),
    ),
  )![0];
  // A half seen colour is laid over the surface's own as a gradient of one colour
  const [, fill] = / from-([a-z-]+\/\d+) /.exec(box) ?? / bg-([a-z-]+(?:\/\d+)?) /.exec(box)!;
  return `bg-${fill}`;
};

describe("the Not final mark", () => {
  const mark = renderToStaticMarkup(h(ClashMark, { kind: "not-final" }));
  const classes = /class="([^"]*)"/.exec(mark)![1]!.split(" ");
  const [fill] = classes.filter((one) => one.startsWith("bg-"));
  const [ink] = classes.filter((one) => /^text-[a-z]+-ink$/.test(one));

  it.each(presets)("reaches 4.5:1 on a grid's cards and on white: $id", (preset) => {
    const stored = {
      ...preset,
      logo: null,
      background: "plain",
      background_image: null,
      language: "en",
    };
    const vars = themeVars(stored as Theme, theme.colors);
    /** What a `bg-…` or `text-…` class paints. */
    const of = (name: string): Paint => {
      const [, role, share = "100"] = /^(?:bg|text)-([a-z-]+)(?:\/(\d+))?$/.exec(name)!;
      const [r, g, b, a] = paint(vars[`--theme-${role}`]!);
      return [r, g, b, (a * Number(share)) / 100];
    };
    const surface = of("bg-surface");
    const backgrounds = {
      white: [255, 255, 255, 1] as Paint,
      surface,
      ...Object.fromEntries(
        (["neutral", "primary", "secondary", "accent"] as const).map((tone) => [
          tone,
          over(of(cardFill(tone)), surface),
        ]),
      ),
    };
    for (const [name, background] of Object.entries(backgrounds)) {
      expect(contrast(of(ink!), over(of(fill!), background)), name).toBeGreaterThanOrEqual(4.5);
    }
  });
});
