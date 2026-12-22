import { defineConfig } from "@playwright/test";

// scripts/smoke.sh starts the stack and says where it is
export default defineConfig({
  testDir: ".",
  outputDir: "../../.skali/smoke",
  use: { baseURL: process.env.SKALI_SMOKE_URL },
});
