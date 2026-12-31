import { describe, expect, it, vi } from "vitest";
import { Button, buttonClass } from "./Button";

const variants = ["accent", "primary", "secondary", "outline", "ghost", "quiet", "danger"] as const;

describe("buttonClass", () => {
  it("looks disabled with aria-disabled and stays still under the pointer", () => {
    for (const variant of variants) {
      const classes = buttonClass(variant).split(" ");
      expect(classes).toContain("aria-disabled:opacity-60");
      expect(classes).toContain("aria-disabled:cursor-default");
      for (const name of classes) {
        if (/(hover|active):/.test(name)) expect(name).toContain("not-aria-disabled:");
      }
    }
  });

  it("gives each variant and size its classes, its motion behind the guards", () => {
    const looks = {
      accent: "bg-accent",
      primary: "bg-primary",
      secondary: "bg-secondary",
      outline: "border-primary-ink/50",
      ghost: "border-current/45",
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
          expect.stringMatching(/(^|:)hover:(after:)?(bg|shadow|opacity)-/),
        );
        for (const name of classes) {
          // Movement: not for those who asked for none
          if (/(translate|scale)-/.test(name)) expect(name).toMatch(/^motion-safe:/);
          // Hover through the guarded variant, not a selector of its own
          expect(name).not.toMatch(/\[[^\]]*:hover|\(hover:/);
        }
      }
    }
    expect(buttonClass("primary")).toBe(buttonClass("primary", "md"));
  });

  it("has the approved shape: round, flat, its label bold and a finger high", () => {
    for (const variant of variants) {
      const classes = buttonClass(variant).split(" ");
      for (const name of ["rounded-full", "font-[650]", "min-h-11", "px-5", "text-base"]) {
        expect(classes).toContain(name);
      }
      // Only the fill answers the pointer: no shadow and no line under it
      expect(classes.filter((name) => /(shadow|after):?/.test(name))).toEqual([]);
    }
    expect(buttonClass("accent")).toContain("hover:bg-accent-hover");
  });
});

describe("Button", () => {
  // A press is a click, also by Enter or Space, and a submit button's click is
  // what sends its form
  it.each([true, "true"] as const)("does nothing when pressed while aria-disabled=%s", (off) => {
    const onClick = vi.fn();
    const preventDefault = vi.fn();
    const button = Button({ type: "submit", "aria-disabled": off, onClick, children: "Save" });

    button.props.onClick({ preventDefault });

    expect([onClick.mock.calls.length, preventDefault.mock.calls.length]).toEqual([0, 1]);
  });
});
