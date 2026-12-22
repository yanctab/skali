import { fileURLToPath, URL } from "node:url";
import { ESLint } from "eslint";
import { describe, expect, it } from "vitest";

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
const eslint = new ESLint({ cwd: path("../.."), overrideConfigFile: path("eslint.config.js") });

/** The modules that lint refuses in this file of a tile frontend. */
async function refused(imports, file = "tiles/news/frontend/src/index.ts") {
  const code = imports.map((source) => `import "${source}";\n`).join("");
  const [{ messages }] = await eslint.lintText(code, { filePath: path(`../../${file}`) });
  return messages.map(({ line }) => imports[line - 1]);
}

describe("tile frontend imports", () => {
  it("allows the client, the kit, React and the tile's own files", async () => {
    expect(await refused(["@skali/client", "@skali/kit", "react", "./Page", "."])).toEqual([]);
  });

  it("refuses skali code, tile code and other packages", async () => {
    const imports = [
      "@skali/ui",
      "react-router",
      "../../../../frontend/ui/src/client",
      "../../../blog/frontend/src/index",
      "../node_modules/react-router",
    ];
    expect(await refused(imports)).toEqual(imports);
  });

  it("allows Vitest in a test file only", async () => {
    expect(await refused(["vitest"], "tiles/news/frontend/src/page.test.ts")).toEqual([]);
    expect(await refused(["vitest"])).toEqual(["vitest"]);
  });

  it("leaves the other frontend packages alone", async () => {
    expect(await refused(["react-router"], "frontend/ui/src/App.tsx")).toEqual([]);
  });
});
