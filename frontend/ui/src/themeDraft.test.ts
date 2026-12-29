import type { Theme } from "@skali/client";
import { describe, expect, it } from "vitest";
import { theme } from "./theme";
import { changedColours, defaultColours, fromPreset, sampleVars, shownColours } from "./themeDraft";
import { presets } from "./themeVars";

const nothingStored: Theme = {
  hero: null,
  accent: null,
  primary: null,
  secondary: null,
  page: null,
  logo: null,
  background: "plain",
  background_image: null,
  language: "en",
};

describe("theme draft", () => {
  it("gives the sample the colours that are not saved yet", () => {
    const draft = { ...shownColours(nothingStored), hero: "#6e1e2d", secondary: "#9b2d40" };
    const vars = sampleVars(draft, nothingStored);
    expect([vars["--theme-hero"], vars["--theme-secondary"]]).toEqual(["#6e1e2d", "#9b2d40"]);
  });

  it("leaves a half-typed colour at its default in the sample", () => {
    const stored = { ...nothingStored, hero: "#43204f" };
    const vars = sampleVars({ ...shownColours(stored), hero: "#6e1" }, stored);
    expect(vars["--theme-hero"]).toBe(theme.colors.hero);
  });

  it("saves a reset as skali's default, not as today's colours", () => {
    const stored = { ...nothingStored, hero: "#43204f", accent: theme.colors.accent };
    expect(changedColours(stored, defaultColours())).toEqual({ hero: null, accent: null });
  });

  it("saves no colour that only shows what is in force already", () => {
    const stored = { ...nothingStored, hero: "#43204f" };
    const blue = presets.find(({ id }) => id === "blue")!;
    expect(changedColours(stored, { ...fromPreset(blue), hero: "#43204f" })).toEqual({});
  });

  it("fills all five pickers from a preset", () => {
    const wine = presets.find(({ id }) => id === "wine")!;
    expect(fromPreset(wine)).toEqual({
      hero: "#641b29",
      primary: "#862638",
      accent: "#f2882b",
      secondary: "#2e5e4e",
      page: "#f8f3ec",
    });
  });
});
