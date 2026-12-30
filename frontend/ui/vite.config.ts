import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import dynamicIconImports from "lucide-react/dynamicIconImports";
import { readFileSync, realpathSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";

// The names of Lucide's icons, without the table that loads them: that table
// is large, and would be in the main bundle with any import of it
const iconNames: Plugin = {
  name: "skali-icon-names",
  resolveId: (id) => (id === "virtual:skali-icon-names" ? `\0${id}` : undefined),
  load: (id) =>
    id === "\0virtual:skali-icon-names"
      ? `export const iconNames = ${JSON.stringify(Object.keys(dynamicIconImports))};`
      : undefined,
};

// The tile frontends of the variant are outside this folder, so Tailwind is
// told where they are, or the classes only a tile uses are left out. They are
// the folders the page registry imports from.
const tileSources = (pages: string | undefined): string[] => {
  if (!pages) return [];
  const imports = readFileSync(pages, "utf8").matchAll(/from "([^"]+)"/g);
  return [...imports].map(([, from]) => dirname(resolve(dirname(pages), from)));
};

const tileClasses: Plugin = {
  name: "skali-tile-classes",
  enforce: "pre",
  transform: (code, id) =>
    id.split("?")[0].endsWith("/src/styles.css")
      ? [
          code,
          ...tileSources(process.env.SKALI_PAGES).map((from) => `@source ${JSON.stringify(from)};`),
        ].join("\n")
      : undefined,
};

// The start page states the panel config's language, which the page is drawn in
// when the server cannot be asked. The recipes write it into the page registry.
const startLanguage: Plugin = {
  name: "skali-start-language",
  transformIndexHtml: (html) => {
    const pages = process.env.SKALI_PAGES;
    const stated = pages && /^export const language = "(\w+)";$/m.exec(readFileSync(pages, "utf8"));
    return stated ? html.replace('<html lang="en">', `<html lang="${stated[1]}">`) : html;
  },
};

export default defineConfig({
  plugins: [react(), tileClasses, tailwindcss(), iconNames, startLanguage],
  resolve: {
    // The variant's page registry, build output that the recipes point at
    alias: process.env.SKALI_PAGES ? { "virtual:skali-pages": process.env.SKALI_PAGES } : {},
    // Tile frontends are outside this folder, and share its React
    dedupe: ["react", "react-dom"],
  },
  server: {
    // `just dev` overrides the port with that of SKALI_PUBLIC_URL. It stays
    // strict: the server refuses writes from any other origin
    port: 5173,
    strictPort: true,
    // The repo being built, which the recipes name. Left to itself Vite takes
    // the nearest folder with a pnpm-workspace.yaml, which in a variant repo is
    // skali/, and would refuse the pages of the variant's own tiles
    fs: process.env.REPO_DIR ? { allow: [realpathSync(process.env.REPO_DIR)] } : {},
    // The browser's Origin header is passed on unchanged
    proxy: {
      "/api": `http://${process.env.SKALI_ADDR ?? "127.0.0.1:8080"}`,
      // The address an LLM client is given, on the same host as the panel
      "/mcp": `http://${process.env.SKALI_ADDR ?? "127.0.0.1:8080"}`,
    },
  },
});
