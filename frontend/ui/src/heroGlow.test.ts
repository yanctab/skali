/// <reference types="node" />
import { PanelSurface, TopBar } from "@skali/kit";
import { readFileSync } from "node:fs";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

// Read from disk: the test runner leaves an imported style sheet empty
const styles = readFileSync(new URL("./styles.css", import.meta.url), "utf8");

describe("the hero glow", () => {
  // It lightens the hero, and accent text on it was only checked against the hero itself
  it("stays above the labels on a narrow screen, where they would lie under it", () => {
    // Measured from the top of the window: the menu bar is 3.75rem, and the
    // hero's content starts 2.5rem under it at the earliest
    expect(styles).toMatch(
      /--hero-glow-shape: ellipse 16rem 6\.25rem at 100% 0;\s*@media \(width >= 48rem\) \{\s*--hero-glow-shape: circle/,
    );
  });

  // One layer that stays with the window, so that there is no line between them
  it("is painted by the menu bar and by what is under it as one layer", () => {
    expect(styles.replace(/\s+/g, " ")).toMatch(
      /\.top-bar::before, \.hero-glow::before, \.panel-glow\.under-bar::before \{[^}]*position: fixed; inset: 0;/,
    );
  });

  it.each([
    ["the menu bar", h(TopBar, { children: null }), "top-bar"],
    ["the panel", h(PanelSurface, { children: null }), "under-bar"],
  ])("is taken by %s", (_, element, name) => {
    expect(renderToStaticMarkup(element)).toMatch(new RegExp(`class="[^"]*\\b${name}\\b`));
  });
});
