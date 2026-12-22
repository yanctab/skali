// The ESLint rules of every frontend package, tile frontends included.
import js from "@eslint/js";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";
import { tileImports } from "./tileImports.js";

export default defineConfig(
  { ignores: ["**/dist/**"] },
  js.configs.recommended,
  tseslint.configs.recommended,
  // The rule itself looks only at files of tiles/<id>/frontend
  {
    plugins: { skali: { rules: { "tile-imports": tileImports } } },
    rules: { "skali/tile-imports": "error" },
  },
);
