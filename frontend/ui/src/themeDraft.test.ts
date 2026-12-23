import { describe, expect, it } from "vitest";
import { fromPreset } from "./themeDraft";
import { presets } from "./themeVars";

describe("theme draft", () => {
  it("fills all five pickers from a preset", () => {
    const wine = presets.find(({ name }) => name === "Wine")!;
    expect(fromPreset(wine)).toEqual({
      hero: "#6e1e2d",
      primary: "#862638",
      accent: "#f2882b",
      secondary: "#9b2d40",
      page: "#f8f3ec",
    });
  });
});
