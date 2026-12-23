import { describe, expect, it } from "vitest";
import * as kit from "./index";

describe("the text marks and light surfaces", () => {
  it("are all exported", () => {
    for (const name of ["Eyebrow", "SectionTitle", "ArrowLink", "Panel", "IconChip", "Badge"]) {
      expect(kit).toHaveProperty(name, expect.any(Function));
    }
  });
});
