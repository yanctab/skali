// Runs the page contract check on one built variant; scripts/contract-pages.sh
// calls it. Vite loads the registry, so that pages in TSX can be imported.
//
//   node check-pages.mjs <registry file> < <output of `describe --json`>

/* global console */
import { readFileSync } from "node:fs";
import process from "node:process";
import { fileURLToPath, URL } from "node:url";
import { runnerImport } from "vite";

const load = async (file) =>
  (await runnerImport(file, { root: fileURLToPath(new URL(".", import.meta.url)) })).module;

const described = JSON.parse(readFileSync(0, "utf8"));
const { modules } = await load(process.argv[2]);
const { pageProblems } = await load(fileURLToPath(new URL("src/pageContract.ts", import.meta.url)));

const problems = pageProblems(described.modules, modules);
for (const problem of problems) {
  console.error(`error: variant ${described.variant}: ${problem}`);
}
process.exitCode = problems.length ? 1 : 0;
