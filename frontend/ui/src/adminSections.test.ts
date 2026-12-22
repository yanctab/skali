import { describe, expect, it } from "vitest";
import { adminMenu } from "./adminSections";

describe("admin sections", () => {
  it.each(["anonymous", "member"] as const)("offers no menu entries to: %s", (viewer) => {
    expect(adminMenu(viewer)).toEqual([]);
  });
});
