/// <reference types="node" />
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

// Read from disk: the test runner leaves an imported style sheet empty
const styles = readFileSync(new URL("./styles.css", import.meta.url), "utf8");

describe("the hero glow", () => {
  // It lightens the hero, and accent text on it was only checked against the hero itself
  it("stays above the labels on a narrow screen, where they would lie under it", () => {
    // The hero's content starts 2.5rem down at the earliest
    expect(styles).toMatch(
      /--hero-glow-shape: ellipse 16rem 2\.5rem at 100% 0;\s*@media \(width >= 48rem\) \{\s*--hero-glow-shape: circle/,
    );
  });
});
