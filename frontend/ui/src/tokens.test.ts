/// <reference types="node" />
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { compile } from "tailwindcss";
import { beforeAll, describe, expect, it } from "vitest";

// Read from disk: the test runner leaves an imported style sheet empty
const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");

const sheets: Record<string, string> = {
  tailwindcss: readFileSync(
    createRequire(import.meta.url).resolve("tailwindcss/index.css"),
    "utf8",
  ),
  "../../kit/src/motion.css": read("../../kit/src/motion.css"),
  "../../kit/src/tokens.css": read("../../kit/src/tokens.css"),
};

// The values are those of the approved design (PRD #568)
let build: (classes: string[]) => string;

beforeAll(async () => {
  ({ build } = await compile(read("./styles.css"), {
    loadStylesheet: async (id, base) => ({ path: id, base, content: sheets[id] }),
  }));
});

/** The declarations the app's style sheet gives a class, on one line. */
function rule(name: string): string {
  const css = build([name]);
  const start = css.indexOf(`.${name.replace(/[:.]/g, "\\$&")} {`);
  if (start < 0) return "";
  let depth = 0;
  for (let at = css.indexOf("{", start); at < css.length; at++) {
    if (css[at] === "{") depth++;
    else if (css[at] === "}" && --depth === 0) return css.slice(start, at).replace(/\s+/g, " ");
  }
  return "";
}

/** What a class gives a property, with a theme variable it points to followed. */
function value(name: string, property: string): string | undefined {
  const given = new RegExp(`[{;] ?${property}: ([^;]+);`).exec(rule(name))?.[1];
  const variable = /^var\((--[\w-]+)\)$/.exec(given ?? "")?.[1];
  if (!variable) return given;
  // A variable of the theme is only set when the app runs, so it stays as it is
  return new RegExp(`${variable}: ([^;]+);`).exec(build([name]))?.[1] ?? given;
}

describe("the design tokens", () => {
  it.each([
    ["rounded-panel", "1.25rem"],
    ["rounded-tile", "1rem"],
    ["rounded-figure", "0.875rem"],
    ["rounded-box", "0.75rem"],
    ["rounded-field", "0.625rem"],
  ])("give one radius to each level: %s", (name, radius) => {
    expect(value(name, "border-radius")).toBe(radius);
  });

  it.each([
    ["text-welcome", "clamp(2.5rem, 7.5vw, 4.5rem)", "1", "-0.035em"],
    ["text-page-title", "clamp(2rem, 6vw, 3rem)", "1.1", "-0.025em"],
    ["text-figure", "clamp(1.75rem, 4vw, 2.25rem)", "1.1", undefined],
    ["text-section-title", "1.375rem", "1.1", undefined],
    ["text-row-lead", "1.1875rem", "1.3", undefined],
    ["text-tile-title", "1.0625rem", "1.3", undefined],
    ["text-brand", "1.2rem", "1.25", undefined],
    ["text-detail", "0.9375rem", "1.45", undefined],
    ["text-badge", "0.8125rem", "1.55", undefined],
  ])("name the type scale: %s", (name, size, height, tracking) => {
    const css = build([name]);
    const token = (suffix: string) => new RegExp(`--${name}${suffix}: ([^;]+);`).exec(css)?.[1];
    expect(rule(name)).toContain(`font-size: var(--${name})`);
    expect([token(""), token("--line-height"), token("--letter-spacing")]).toEqual([
      size,
      height,
      tracking,
    ]);
  });

  it.each([
    [
      "shadow-tile",
      [
        "inset 0 1px 0 var(--theme-glass-edge)",
        "0 1px 2px var(--theme-shade-near)",
        "0 14px 30px -14px var(--theme-shade-far)",
      ],
    ],
    [
      "shadow-tile-hover",
      [
        "inset 0 1px 0 var(--theme-glass-edge)",
        "0 2px 4px var(--theme-shade-near)",
        "0 26px 44px -16px var(--theme-shade-far)",
      ],
    ],
    [
      "shadow-figure",
      ["inset 0 1px 0 var(--theme-glass-edge)", "0 12px 26px -14px var(--theme-shade-far)"],
    ],
    [
      "shadow-panel",
      [
        "0 0 0 1px var(--theme-border)",
        "0 1px 2px var(--theme-page-shade-near)",
        "0 22px 40px -24px var(--theme-page-shade-far)",
      ],
    ],
  ])("name the elevation: %s", (name, layers) => {
    // Tailwind puts each colour behind a variable that a `shadow-<colour>` class sets
    const shadow = rule(name).replace(/var\(--tw-shadow-color, (var\([^)]*\))\)/g, "$1");
    expect(shadow).toContain(`--tw-shadow: ${layers.join(", ")};`);
  });

  const fill = (top: string) =>
    `linear-gradient(165deg, var(--theme-${top}), var(--theme-glass-foot)), ` +
    "linear-gradient(var(--theme-glass-under), var(--theme-glass-under))";

  it.each([
    ["glass", "glass-top"],
    ["glass-hover", "glass-top-hover"],
  ])("fill a surface with glass: %s", (name, top) => {
    expect(value(name, "background-image")).toBe(fill(top));
  });

  it("blur what is behind the glass", () => {
    expect(value("glass", "backdrop-filter")).toBe("blur(12px) saturate(140%)");
  });

  it.each([
    ["border-glass-line", "border-color", "glass-line"],
    ["border-glass-line-hover", "border-color", "glass-line-hover"],
    ["from-glow-2", "--tw-gradient-from", "glow-2"],
    ["border-field", "border-color", "field"],
    ["bg-read-only", "background-color", "read-only"],
  ])(
    "name the colours of the glass, the second glow and a field: %s",
    (name, property, variable) => {
      expect(value(name, property)).toBe(`var(--theme-${variable})`);
    },
  );
});

describe("the kit catalogue", () => {
  const catalogue = read("../../kit/README.md");
  // What `tokens.css` names: the theme's tokens, each as the class it gives, and its utilities
  const prefixes: Record<string, string> = {
    radius: "rounded",
    text: "text",
    shadow: "shadow",
  };
  const tokens = read("../../kit/src/tokens.css");
  const named = [
    ...[...tokens.matchAll(/^ {2}--(radius|text|shadow)-([a-z]+(?:-[a-z]+)*):/gm)].map(
      ([, kind, name]) => `${prefixes[kind]}-${name}`,
    ),
    ...[...tokens.matchAll(/^@utility ([\w-]+)/gm)].map(([, name]) => name),
  ];

  it("reads the tokens from the style sheet", () => {
    expect(named).toContain("rounded-panel");
    expect(named).toContain("glass-hover");
  });

  it.each([...named, "glass-line", "glass-line-hover", "glow-2", "field", "read-only"])(
    "says when to use %s",
    (name) => {
      // A table row: the name, then its "use when" line
      expect(catalogue).toMatch(new RegExp(`^\\| \`${name}\` +\\| [^|\\s][^|]*\\|$`, "m"));
    },
  );
});
