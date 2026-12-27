// Dates, numbers and names are written and compared by the kit's helpers, in
// the chosen language (ADR 0032, sections 4 and 6).
import path from "node:path";

const CHECKED = /\/(tiles\/[^/]+\/frontend|frontend\/(ui|kit))\/src\//;
// The helpers themselves, and tests
const NOT_CHECKED = /\/frontend\/kit\/src\/format\.ts$|\.test\.tsx?$/;
const METHODS = new Set([
  "toLocaleString",
  "toLocaleDateString",
  "toLocaleTimeString",
  "localeCompare",
]);
// What `Intl` has that no language has a say in
const NO_LANGUAGE = new Set(["supportedValuesOf"]);

export const localeCalls = {
  meta: {
    type: "problem",
    schema: [],
    messages: {
      refused:
        "'{{call}}' does not follow the chosen language: use the kit's dateFormat, formatNumber or compareNames (ADR 0032).",
    },
  },
  create(context) {
    const file = context.filename.split(path.sep).join("/");
    if (!CHECKED.test(file) || NOT_CHECKED.test(file)) return {};
    const refuse = (node, call) => context.report({ node, messageId: "refused", data: { call } });

    return {
      Identifier(node) {
        const { parent } = node;
        // A type, such as `Intl.DateTimeFormatOptions`, writes nothing
        if (node.name !== "Intl" || parent.type === "TSQualifiedName") return;
        if (parent.object === node && NO_LANGUAGE.has(parent.property.name)) return;
        refuse(node, "Intl");
      },
      MemberExpression({ property, computed }) {
        const name = computed ? property.value : property.name;
        if (METHODS.has(name)) refuse(property, name);
      },
    };
  },
};
