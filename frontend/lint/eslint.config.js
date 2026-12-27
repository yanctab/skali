// The ESLint rules of every frontend package, tile frontends included.
import js from "@eslint/js";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";
import { pageTexts } from "./pageTexts.js";
import { themeColours } from "./themeColours.js";
import { themeStyles } from "./themeStyles.js";
import { tileImports } from "./tileImports.js";

export default defineConfig(
  { ignores: ["**/dist/**"] },
  js.configs.recommended,
  tseslint.configs.recommended,
  // Each rule itself chooses the files it looks at
  {
    plugins: {
      skali: {
        rules: {
          "page-texts": pageTexts,
          "tile-imports": tileImports,
          "theme-colours": themeColours,
          "theme-styles": themeStyles,
        },
      },
    },
    rules: {
      "skali/page-texts": "error",
      "skali/tile-imports": "error",
      "skali/theme-colours": "error",
      "skali/theme-styles": "error",
    },
  },
);
