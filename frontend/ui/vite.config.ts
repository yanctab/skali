import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import dynamicIconImports from "lucide-react/dynamicIconImports";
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

export default defineConfig({
  plugins: [react(), tailwindcss(), iconNames],
  resolve: {
    // The variant's page registry, build output that the recipes point at
    alias: process.env.SKALI_PAGES ? { "virtual:skali-pages": process.env.SKALI_PAGES } : {},
    // Tile frontends are outside this folder, and share its React
    dedupe: ["react", "react-dom"],
  },
  server: {
    // `just dev` tells the server this is its public address, so the port
    // is fixed: the server refuses writes from any other origin
    port: 5173,
    strictPort: true,
    // The browser's Origin header is passed on unchanged
    proxy: {
      "/api": `http://${process.env.SKALI_ADDR ?? "127.0.0.1:8080"}`,
      // The address an LLM client is given, on the same host as the panel
      "/mcp": `http://${process.env.SKALI_ADDR ?? "127.0.0.1:8080"}`,
    },
  },
});
