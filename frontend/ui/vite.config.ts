import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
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
    proxy: { "/api": `http://${process.env.SKALI_ADDR ?? "127.0.0.1:8080"}` },
  },
});
