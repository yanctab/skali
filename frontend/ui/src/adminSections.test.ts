import { describe, expect, it } from "vitest";
import { adminMenu } from "./adminSections";

describe("admin sections", () => {
  it.each(["anonymous", "member"] as const)("offers no menu entries to: %s", (viewer) => {
    expect(adminMenu(viewer)).toEqual([]);
  });

  it("offers an admin Panel, Users and Groups, in that order", () => {
    expect(adminMenu("admin").map(({ label }) => label)).toEqual(["Panel", "Users", "Groups"]);
  });
});
