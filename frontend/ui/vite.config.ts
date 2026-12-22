import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    // `just dev` tells the server this is its public address, so the port
    // is fixed: the server refuses writes from any other origin
    port: 5173,
    strictPort: true,
    // The browser's Origin header is passed on unchanged
    proxy: { "/api": `http://${process.env.SKALI_ADDR ?? "127.0.0.1:8080"}` },
  },
});
