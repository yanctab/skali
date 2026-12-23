import { describe, expect, it } from "vitest";
import { themeFirst } from "./themeFirst";

describe("the first draw", () => {
  const stored = {
    hero: "#17402f",
    accent: null,
    primary: null,
    secondary: null,
    page: null,
    logo: null,
    background: "plain" as const,
    background_image: null,
  };

  it("waits for the stored theme", async () => {
    const drawn: unknown[] = [];
    await themeFirst(
      () => Promise.resolve(stored),
      (theme) => drawn.push(theme),
    );
    expect(drawn).toEqual([stored]);
  });

  it("uses the defaults when the theme cannot be loaded", async () => {
    const drawn: unknown[] = [];
    await themeFirst(
      () => Promise.reject(new Error("offline")),
      (theme) => drawn.push(theme),
    );
    expect(drawn).toEqual([null]);
  });
});
