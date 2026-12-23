import { describe, expect, it } from "vitest";
import { theme } from "./theme";
import { themeVars } from "./themeVars";

describe("theme variables", () => {
  it("derives the text colours and the glow from the chosen colours", () => {
    const chosen = { hero: "#ffffff", accent: "#43204f", primary: "#f5cf5b" };
    expect(themeVars(chosen, theme.colors)).toEqual({
      "--theme-hero": "#ffffff",
      "--theme-on-hero": "#1d130d",
      "--theme-accent": "#43204f",
      "--theme-on-accent": "#ffffff",
      "--theme-glow": "#43204f2e",
      "--theme-primary": "#f5cf5b",
      "--theme-on-primary": "#1d130d",
    });
  });

  // Only these seven, so the fonts are left alone
  it("gives the compiled defaults, and colours only, without a stored theme", () => {
    expect(themeVars(null, theme.colors)).toEqual({
      "--theme-hero": "#10344e",
      "--theme-on-hero": "#ffffff",
      "--theme-accent": "#ff9f6e",
      "--theme-on-accent": "#1d130d",
      "--theme-glow": "#ff9f6e2e",
      "--theme-primary": "#1f5f8b",
      "--theme-on-primary": "#ffffff",
    });
  });
});
