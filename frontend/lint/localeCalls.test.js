import { fileURLToPath, URL } from "node:url";
import { ESLint } from "eslint";
import { describe, expect, it } from "vitest";

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
const eslint = new ESLint({ cwd: path("../.."), overrideConfigFile: path("eslint.config.js") });

/** The lines of code that lint refuses in this file. */
async function refused(lines, file = "tiles/news/frontend/src/index.ts") {
  const [result] = await eslint.lintText(lines.join("\n"), { filePath: path(`../../${file}`) });
  return result.messages
    .filter(({ ruleId }) => ruleId === "skali/locale-calls")
    .map(({ line }) => lines[line - 1]);
}

describe("writing dates and numbers and comparing names", () => {
  const calls = [
    'export const a = new Intl.DateTimeFormat("en-GB");',
    "export const { NumberFormat } = Intl;",
    "export const c = new Date().toLocaleString();",
    "export const d = new Date().toLocaleDateString();",
    'export const e = new Date()["toLocaleTimeString"]();',
    'export const f = (a: string) => a.localeCompare("b");',
  ];

  it("is refused without the kit's helpers", async () => {
    expect(await refused(calls)).toEqual(calls);
    expect(await refused(calls, "frontend/ui/src/page.ts")).toEqual(calls);
    expect(await refused(calls, "frontend/kit/src/calendar.ts")).toEqual(calls);
  });

  it("is allowed in the helpers and in tests", async () => {
    expect(await refused(calls, "frontend/kit/src/format.ts")).toEqual([]);
    expect(await refused(calls, "frontend/ui/src/page.test.ts")).toEqual([]);
  });

  it("is not meant by a type, the list of timezones or a change of case", async () => {
    const lines = [
      "export type Options = Intl.DateTimeFormatOptions;",
      'export const zones = Intl.supportedValuesOf("timeZone");',
      'export const lower = "A".toLocaleLowerCase();',
    ];
    expect(await refused(lines)).toEqual([]);
  });
});
