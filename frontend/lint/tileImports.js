// What a tile frontend may import (ADR 0014, section 3): the client, the kit,
// React and its own files. Its tests may also import Vitest.
import path from "node:path";

const TILE_FRONTEND = /^.*\/tiles\/[^/]+\/frontend(?=\/)/;
const ALLOWED = /^(@skali\/client|@skali\/kit|react(\/.*)?)$/;
const TEST_FILE = /\.test\.tsx?$/;

function allowed(source, file, folder) {
  if (ALLOWED.test(source) || (source === "vitest" && TEST_FILE.test(file))) return true;
  if (!source.startsWith(".")) return false;
  const target = path.resolve(path.dirname(file), source);
  const inside = path.relative(folder, target);
  return !inside.startsWith("..") && !inside.split(path.sep).includes("node_modules");
}

export const tileImports = {
  meta: {
    type: "problem",
    schema: [],
    messages: {
      refused:
        "A tile frontend may import only @skali/client, @skali/kit, react and its own files, not '{{source}}' (ADR 0014).",
    },
  },
  create(context) {
    const file = context.filename.split(path.sep).join("/");
    const folder = TILE_FRONTEND.exec(file)?.[0];
    if (!folder) return {};

    function check(node) {
      // A dynamic import of something computed cannot be checked, so it is refused
      const source = typeof node?.value === "string" ? node.value : null;
      if (node && (source === null || !allowed(source, file, folder))) {
        context.report({ node, messageId: "refused", data: { source: source ?? "an expression" } });
      }
    }

    return {
      ImportDeclaration: (node) => check(node.source),
      ExportNamedDeclaration: (node) => check(node.source),
      ExportAllDeclaration: (node) => check(node.source),
      ImportExpression: (node) => check(node.source),
      TSImportType: (node) => check(node.source),
    };
  },
};
