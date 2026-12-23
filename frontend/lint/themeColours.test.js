import { fileURLToPath, URL } from "node:url";
import { ESLint } from "eslint";
import { describe, expect, it } from "vitest";

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
const eslint = new ESLint({ cwd: path("../.."), overrideConfigFile: path("eslint.config.js") });

/** What lint says about the colours of this code in this file. */
async function messages(code, file) {
  const [result] = await eslint.lintText(code, { filePath: path(`../../${file}`) });
  return result.messages.filter(({ ruleId }) => ruleId === "skali/theme-colours");
}

/** The class names that lint refuses in this file. */
async function refused(classes, file = "tiles/news/frontend/src/index.tsx") {
  const code = classes.map((name) => `export const _ = <p className="${name}" />;\n`).join("");
  return (await messages(code, file)).map(({ line }) => classes[line - 1]);
}

describe("colours in a tile frontend", () => {
  it("refuses arbitrary colour values and Tailwind's palette", async () => {
    const classes = [
      "bg-[#ff0000]",
      "text-[rgb(1,2,3)]",
      "border-[hsl(0_100%_50%)]",
      "shadow-[0_0_4px_oklch(0.5_0.1_20)]",
      "bg-[red]",
      "[color:white]",
      "text-red-500",
      "hover:bg-slate-100",
      "bg-white",
      "ring-black/15",
    ];
    expect(await refused(classes)).toEqual(classes);
  });

  it("allows the theme's role colours", async () => {
    const classes = ["bg-accent", "text-secondary-ink", "bg-danger/10", "whitespace-nowrap"];
    expect(await refused(classes)).toEqual([]);
  });

  it("names ADR 0019", async () => {
    const [{ message }] = await messages(
      'export const c = "bg-[#ff0000]";',
      "tiles/news/frontend/src/c.ts",
    );
    expect(message).toContain("ADR 0019");
  });

  it("reads template text", async () => {
    const code = "export const c = (on: string) => `text-red-500 ${on}`;";
    expect(await messages(code, "tiles/news/frontend/src/c.ts")).toHaveLength(1);
  });
});

describe("what else is read", () => {
  it("refuses a colour in an inline style, an SVG attribute and a style object", async () => {
    const code = [
      'export const a = <p style={{ color: "red" }} />;',
      'export const b = <p style={{ boxShadow: "0 0 4px black" }} />;',
      'export const c = <path fill="white" />;',
      'export const d = { backgroundColor: "tomato" };',
      'export const e = "#ff0000";',
    ].join("\n");
    expect(await messages(code, "tiles/news/frontend/src/c.tsx")).toHaveLength(5);
  });

  it("allows theme variables", async () => {
    const code = [
      'export const a = <p style={{ color: "var(--theme-accent)" }} />;',
      'export const b = <p className="bg-[var(--theme-hero)] text-(--theme-on-hero)" />;',
      'export const c = "color-mix(in srgb, var(--theme-primary) 40%, transparent)";',
      'export const d = "rgb(from var(--theme-primary) r g b / 50%)";',
    ].join("\n");
    expect(await messages(code, "tiles/news/frontend/src/c.tsx")).toEqual([]);
  });

  it("allows links to a place on a page and words outside a style", async () => {
    const code = [
      'export const a = <a href="#add">Add</a>;',
      'export const b = <p title="The red team">red</p>;',
    ].join("\n");
    expect(await messages(code, "tiles/news/frontend/src/c.tsx")).toEqual([]);
  });
});

describe("which files are checked", () => {
  const classes = ["bg-[#ff0000]", "text-red-500", "bg-accent"];
  const hard = classes.slice(0, 2);

  it("checks the panel app, and a tile of skali in a variant repo", async () => {
    expect(await refused(classes, "frontend/ui/src/App.tsx")).toEqual(hard);
    expect(await refused(classes, "skali/tiles/news/frontend/src/index.tsx")).toEqual(hard);
  });

  it("leaves the kit alone", async () => {
    expect(await refused(classes, "frontend/kit/src/Button.tsx")).toEqual([]);
  });

  it("leaves the files that define the theme alone", async () => {
    const code = 'export const primary = "#1f5f8b";';
    expect(await messages(code, "frontend/ui/src/theme.ts")).toEqual([]);
    expect(await messages(code, "frontend/ui/src/themeVars.ts")).toEqual([]);
    expect(await messages(code, "frontend/ui/src/ThemePage.tsx")).toHaveLength(1);
  });
});
