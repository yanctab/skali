import { describe, expect, it } from "vitest";
import { buttonClass } from "./Button";

const variants = ["accent", "primary", "secondary", "ghost", "quiet", "danger"] as const;

describe("buttonClass", () => {
  it("gives each variant and size its classes, its motion behind the guards", () => {
    const looks = {
      accent: "bg-accent",
      primary: "bg-primary",
      secondary: "bg-secondary",
      ghost: "border-current",
      quiet: "text-primary-ink",
      danger: "bg-danger",
    };
    const sizes = { sm: "text-sm", md: "py-2", lg: "text-lg" };
    for (const variant of variants) {
      for (const size of ["sm", "md", "lg"] as const) {
        const classes = buttonClass(variant, size).split(" ");
        expect(classes).toContain(looks[variant]);
        expect(classes).toContain(sizes[size]);
        // Something answers the pointer also without motion
        expect(classes).toContainEqual(
          expect.stringMatching(/^\[@media\(hover:hover\)\]:.*hover:(bg|shadow)-/),
        );
        for (const name of classes) {
          // Movement: not for those who asked for none
          if (/(translate|scale)-/.test(name)) expect(name).toMatch(/^motion-safe:/);
          // A touch screen keeps the hover on what was tapped
          if (/hover:(?!hover\))/.test(name)) expect(name).toContain("[@media(hover:hover)]:");
        }
      }
    }
    expect(buttonClass("primary")).toBe(buttonClass("primary", "md"));
  });
});
