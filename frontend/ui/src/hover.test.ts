/// <reference types="node" />
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { compile } from "tailwindcss";
import { describe, expect, it } from "vitest";

// Read from disk: the test runner leaves an imported style sheet empty
const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");

const sources = import.meta.glob<string>(
  ["./**/*.tsx", "../../kit/src/**/*.{ts,tsx}", "!**/*.test.*"],
  { query: "?raw", import: "default", eager: true },
);

const sheets: Record<string, string> = {
  tailwindcss: readFileSync(
    createRequire(import.meta.url).resolve("tailwindcss/index.css"),
    "utf8",
  ),
  "../../kit/src/motion.css": read("../../kit/src/motion.css"),
  "../../kit/src/tokens.css": read("../../kit/src/tokens.css"),
};

/** Every rule that answers a hover, as the selectors and queries around it. */
function hoverRules(css: string): string[] {
  const open: string[] = [];
  const found: string[] = [];
  let prelude = "";
  for (const char of css.replace(/\/\*[\s\S]*?\*\//g, "")) {
    if (char === "{") {
      open.push(prelude.trim());
      if (/:hover(?![\w-])/.test(prelude)) found.push(open.join(" "));
      prelude = "";
    } else if (char === "}" || char === ";") {
      if (char === "}") open.pop();
      prelude = "";
    } else prelude += char;
  }
  return found;
}

describe("hover in the app's style sheet", () => {
  it("answers only a pointer that can hover, and never a finger", async () => {
    const { build } = await compile(read("./styles.css"), {
      loadStylesheet: async (id, base) => ({ path: id, base, content: sheets[id] }),
    });
    const words = Object.values(sources).flatMap((source) => source.split(/[\s"'`{}]+/));
    const rules = hoverRules(build(words));
    // The kit's buttons, links and tiles, the menu entries and the plain links
    expect(rules.length).toBeGreaterThan(20);
    for (const rule of rules) {
      expect(rule).toContain("(hover: hover)");
      expect(rule).toContain(":root:not([data-touch])");
    }
  });
});
