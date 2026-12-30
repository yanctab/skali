import type { User } from "@skali/client";
import { describe, expect, it } from "vitest";
import { backLink } from "./backLink";

const visitor = { user: null, visitor: true };
const member = { user: { display_name: "Ann Berg" } as User, visitor: false };

describe("the link back to the panel", () => {
  it("is not on the login page for someone who is logged out", () => {
    expect(backLink(visitor, "/login")).toBeUndefined();
  });

  it("is still on the other pages, and for someone who is logged in", () => {
    const link = { label: "Panel", name: "Back to Panel", target: "/" };
    expect([
      backLink(member, "/login"),
      backLink(member, "/account"),
      backLink(visitor, "/setup"),
    ]).toEqual([link, link, link]);
  });
});
