import type { ReactElement, ReactNode } from "react";
import { describe, expect, it } from "vitest";
import * as kit from "./index";

/** Every class an element and what is inside it carry. */
function classes(node: ReactNode): string[] {
  if (Array.isArray(node)) return node.flatMap(classes);
  if (!node || typeof node !== "object" || !("props" in node)) return [];
  const { className, children } = (
    node as ReactElement<{ className?: string; children?: ReactNode }>
  ).props;
  return [...(className?.split(" ") ?? []), ...classes(children)];
}

describe("the text marks and light surfaces", () => {
  it("are all exported", () => {
    for (const name of ["Eyebrow", "SectionTitle", "ArrowLink", "Panel", "IconChip", "Badge"]) {
      expect(kit).toHaveProperty(name, expect.any(Function));
    }
  });

  it("lets the section title be pointed to by id", () => {
    expect(kit.SectionTitle({ id: "news", children: "News" }).props).toHaveProperty("id", "news");
  });

  it("answer the pointer, moving only behind the guards", () => {
    const moving = {
      ArrowLink: kit.ArrowLink({ href: "/", children: "All news" }),
      Panel: kit.Panel({ children: "x", clickable: true }),
      IconChip: kit.IconChip({ children: "x" }),
    };
    for (const [name, element] of Object.entries(moving)) {
      const all = classes(element);
      expect(all, name).toContainEqual(expect.stringMatching(/hover.*:(bg|shadow)-/));
      for (const one of all) {
        // An underline that drops under the pointer moves too
        if (/(translate|scale)-|hover.*underline-offset-/.test(one)) {
          expect(one, name).toMatch(/^motion-safe:/);
        }
        // Hover through the guarded variants, not a selector of its own
        expect(one, name).not.toMatch(/\[[^\]]*hover/);
      }
    }
    for (const name of ["ArrowLink", "Panel"] as const) {
      expect(classes(moving[name]), name).toContainEqual(
        expect.stringMatching(/:-?translate-[xy]-/),
      );
    }
    // A panel that leads nowhere stays put
    expect(classes(kit.Panel({ children: "x" })).join(" ")).not.toMatch(/hover|translate/);
  });

  it("come in their tones, and the eyebrow in a light and a dark look", () => {
    const badges = {
      neutral: "text-text",
      primary: "text-primary-ink",
      secondary: "text-secondary-ink",
      accent: "text-accent-ink",
      danger: "text-danger",
    } as const;
    for (const [tone, colour] of Object.entries(badges)) {
      const badge = kit.Badge({ children: "x", tone: tone as keyof typeof badges });
      expect(classes(badge)).toContain(colour);
    }
    for (const tone of ["primary", "secondary", "accent"] as const) {
      expect(classes(kit.IconChip({ children: "x", tone }))).toContain(`bg-${tone}-tint`);
    }
    expect(classes(kit.Eyebrow({ children: "x" }))).toContain("text-secondary-ink");
    expect(classes(kit.Eyebrow({ children: "x", on: "dark" }))).toContain("text-accent");
  });

  it("have the shape and type of the approved design", () => {
    const badge = classes(kit.Badge({ children: "x", tone: "primary", on: "dark" }));
    expect(badge).toEqual(
      expect.arrayContaining(["text-badge", "font-[650]", "bg-primary-on-dark/14"]),
    );
    expect(classes(kit.IconChip({ children: "x" }))).toEqual(
      expect.arrayContaining(["size-10", "rounded-box"]),
    );
    expect(classes(kit.ArrowLink({ href: "/", children: "x" }))).toEqual(
      expect.arrayContaining(["no-underline", "min-h-11", "text-primary-ink"]),
    );
  });

  it("lets a long badge wrap within its line instead of running out of it", () => {
    const badge = classes(kit.Badge({ children: "x" }));
    expect(badge).toContain("max-w-full");
    expect(badge).not.toContain("whitespace-nowrap");
  });
});
