import { fileURLToPath, URL } from "node:url";
import { ESLint } from "eslint";
import { describe, expect, it } from "vitest";

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
const eslint = new ESLint({ cwd: path("../.."), overrideConfigFile: path("eslint.config.js") });

/** What lint says about the looks of this code in this file. */
async function messages(code, file = "tiles/news/frontend/src/index.tsx") {
  const [result] = await eslint.lintText(code, { filePath: path(`../../${file}`) });
  return result.messages.filter(({ ruleId }) => ruleId === "skali/theme-styles");
}

/** The class names that lint refuses in this file. */
async function refused(classes, file) {
  const code = classes.map((name) => `export const _ = <p className="${name}" />;\n`).join("");
  return (await messages(code, file)).map(({ line }) => classes[line - 1]);
}

/** The lines of code that lint refuses. */
async function refusedLines(lines) {
  return (await messages(lines.join("\n"))).map(({ line }) => lines[line - 1]);
}

describe("a tile's own look is refused", () => {
  it("refuses a radius", async () => {
    const classes = ["rounded", "rounded-lg", "sm:rounded-t-[4px]"];
    expect(await refused(classes)).toEqual(classes);
    const lines = [
      "export const a = <p style={{ borderRadius: 4 }} />;",
      "export const b = { borderTopLeftRadius: 4 };",
    ];
    expect(await refusedLines(lines)).toEqual(lines);
  });

  it("refuses a shadow", async () => {
    const classes = ["shadow", "shadow-md", "inset-shadow-sm", "drop-shadow-lg"];
    expect(await refused(classes)).toEqual(classes);
    const lines = ['export const a = <p style={{ boxShadow: "none" }} />;'];
    expect(await refusedLines(lines)).toEqual(lines);
  });

  it("refuses a font family", async () => {
    const classes = [
      "font-sans",
      "font-serif",
      "font-mono",
      "font-display",
      "font-body",
      "font-hand",
      "font-wordmark",
      "font-[Inter]",
      "font-(family-name:--own)",
    ];
    expect(await refused(classes)).toEqual(classes);
    const lines = ['export const a = <p style={{ fontFamily: "Inter" }} />;'];
    expect(await refusedLines(lines)).toEqual(lines);
  });

  it("refuses a type size", async () => {
    const classes = [
      "text-xs",
      "text-base",
      "md:text-9xl",
      "text-sm/6",
      "text-[13px]",
      "text-[clamp(1rem,2vw,2rem)]",
      "text-(length:--own)",
      "leading-6",
      "tracking-tight",
      "-tracking-wide",
    ];
    expect(await refused(classes)).toEqual(classes);
  });

  it("refuses an arbitrary spacing or size", async () => {
    const classes = [
      "p-[3px]",
      "-mt-[2px]",
      "gap-x-[5px]",
      "space-y-[1rem]",
      "w-[320px]",
      "h-(--own)",
      "min-h-[10rem]",
      "max-w-[40ch]",
      "inset-[1px]",
      "top-[3px]!",
      "!size-[2rem]",
    ];
    expect(await refused(classes)).toEqual(classes);
  });

  it("refuses effects and motion", async () => {
    const classes = [
      "backdrop-blur-sm",
      "blur",
      "blur-md",
      "bg-linear-to-r",
      "bg-radial",
      "bg-gradient-to-b",
      "transition",
      "transition-colors",
      "duration-200",
      "ease-out",
      "animate-spin",
      "hover:-translate-y-1",
      "motion-safe:group-hover:translate-x-1",
    ];
    expect(await refused(classes)).toEqual(classes);
  });

  it("reads template text and class names kept in a constant", async () => {
    const lines = [
      "export const a = (on: string) => `rounded-full ${on}`;",
      'export const b = "flex shadow";',
    ];
    expect(await refusedLines(lines)).toEqual(lines);
  });

  it("points to the kit", async () => {
    const [{ message }] = await messages('export const c = "rounded-lg";');
    expect(message).toContain("'rounded-lg'");
    expect(message).toContain("frontend/kit/README.md");
  });
});

describe("what a page still writes itself", () => {
  it("allows layout and the spacing scale", async () => {
    const classes = [
      "flex",
      "grid",
      "grid-cols-[4rem_1fr]",
      "items-center",
      "justify-between",
      "gap-4",
      "p-6",
      "-mt-2",
      "w-full",
      "max-w-md",
      "min-h-0",
      "inset-0",
      "sm:hidden",
      "sr-only",
      "translate-x-1",
    ];
    expect(await refused(classes)).toEqual([]);
  });

  it("allows text alignment and wrapping, font weights and the theme's colours", async () => {
    const classes = [
      "text-center",
      "text-balance",
      "font-semibold",
      "font-[600]",
      "text-muted",
      "text-accent-ink",
      "text-[var(--theme-on-hero)]",
      "bg-accent",
    ];
    expect(await refused(classes)).toEqual([]);
  });

  it("allows the theme's named type tokens", async () => {
    expect(await refused(["text-row-lead"])).toEqual([]);
  });

  it("allows words of a sentence", async () => {
    const lines = [
      'export const a = "Amounts are rounded down.";',
      'export const b = <p title="Show the shadow plan">Blur</p>;',
      'export const c = "Season transition";',
    ];
    expect(await refusedLines(lines)).toEqual([]);
  });

  it("allows a string that only names a font as data", async () => {
    const lines = [
      'export const fonts = ["Inter", "Roboto Condensed", "Bebas Neue"];',
      'export const field = { field: "font", font: "Oswald" };',
    ];
    expect(await refusedLines(lines)).toEqual([]);
  });
});

describe("which files are checked", () => {
  const classes = ["rounded-lg", "flex"];
  const own = classes.slice(0, 1);

  it("checks the panel app, and a tile of skali in a variant repo", async () => {
    expect(await refused(classes, "frontend/ui/src/App.tsx")).toEqual(own);
    expect(await refused(classes, "skali/tiles/news/frontend/src/index.tsx")).toEqual(own);
  });

  it("leaves the kit alone", async () => {
    expect(await refused(classes, "frontend/kit/src/Button.tsx")).toEqual([]);
  });

  it("leaves tests alone, which name the kit's classes and draw no page", async () => {
    expect(await refused(classes, "frontend/ui/src/tokens.test.ts")).toEqual([]);
  });

  it("leaves the files that define the theme alone", async () => {
    const code = 'export const look = { fontFamily: "Figtree" };';
    expect(await messages(code, "frontend/ui/src/theme.ts")).toEqual([]);
    expect(await messages(code, "frontend/ui/src/themeVars.ts")).toEqual([]);
    expect(await messages(code, "frontend/ui/src/ThemePage.tsx")).toHaveLength(1);
  });
});
