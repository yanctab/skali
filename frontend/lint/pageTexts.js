// No text a person reads or hears is written into a page: it stands in the
// module's text files (ADR 0032, section 6). Where a page shows a string, any
// word is refused; elsewhere, what reads as words and not as code.
import path from "node:path";

const CHECKED = /\/(tiles\/[^/]+\/frontend|frontend\/(ui|kit))\/src\//;
const NOT_CHECKED = /\/src\/texts\/|\.test\.tsx?$/;

// Names whose value is read, as an attribute and as the key of an object
const TEXT_NAMES = [
  ...["label", "title", "description", "lead", "placeholder", "alt", "eyebrow"],
  ...["hint", "heading", "confirmLabel", "word", "words"],
];
// As an attribute only: in an object these often name a code word
const TEXT_ATTRIBUTES = new Set([
  ...TEXT_NAMES,
  ...["badge", "status", "error", "note", "detail", "empty"],
  ...["aria-label", "aria-description", "aria-roledescription", "aria-valuetext"],
  "aria-placeholder",
]);
const TEXT_KEYS = new Set(TEXT_NAMES);
// Attributes and keys whose value is code, however it reads
const CODE_NAMES = new Set(["className", "class", "style", "rel", "sandbox"]);

const LETTER = /\p{L}/u;
// A capitalised word by itself, such as `Public` or `Saving…`
const ONE_WORD = /^\p{Lu}\p{Ll}+[.!?…:]?$/u;
// A word as prose has it: no part of a class name, an address or a code word
const PLAIN = /^[("'“‘]*(\p{L}+(['’]\p{L}+)*|\d+|\{\})[)"'”’.,:;!?…]*$/u;
// A word with hyphens, which only a sentence is read with: in a string that is
// none, it is as likely a class name
const HYPHENED = /^[("'“‘]*\p{L}+(-\p{L}+)+[)"'”’.,:;!?…]*$/u;
// Stands for what a template puts in
const PUT_IN = "{}";
// A sentence starts with a capital or what is put in, or ends as one does
const SENTENCE = /^(\p{Lu}|\{\})|\p{L}[.!?…]$/u;
// A class name or the like: lower case, with a sign that no word has
const CLASS_NAME = /^[^\p{Lu}]*[-/_:[\]][^\p{Lu}]*$/u;

/** Whether the string reads as words for a person, wherever it is kept. */
function readsAsWords(text) {
  const trimmed = text.trim();
  const words = trimmed.split(/\s+/);
  if (words.length === 1) return ONE_WORD.test(trimmed);
  const sentence = SENTENCE.test(trimmed);
  const plain = words.map((word) => PLAIN.test(word) || (sentence && HYPHENED.test(word)));
  // What is no sentence has plain words only, and is no list, such as a selector
  if (!sentence) {
    if (!plain.every(Boolean)) return false;
    if (words.slice(0, -1).every((word) => word.endsWith(","))) return false;
  }
  return words.some(
    (word, at) =>
      plain[at] && plain[at + 1] && LETTER.test(`${word}${words[at + 1]}`.replaceAll(PUT_IN, "")),
  );
}

/** Whether every word of the string is a class name. */
const isClassNames = (text) =>
  text
    .trim()
    .split(/\s+/)
    .every((word) => CLASS_NAME.test(word));

const nameOf = (node) => node?.name ?? node?.value;

/** Where the node's value ends up, through what only chooses or joins strings. */
function destination(node) {
  let at = node;
  for (;;) {
    const { parent } = at;
    const passes =
      (parent.type === "ConditionalExpression" && parent.test !== at) ||
      parent.type === "LogicalExpression" ||
      (parent.type === "BinaryExpression" && parent.operator === "+") ||
      parent.type === "TemplateLiteral" ||
      parent.type === "TSAsExpression";
    if (!passes) return at;
    at = parent;
  }
}

/** Whether the page shows what is written here. */
function shown(node) {
  const at = destination(node);
  const { parent } = at;
  if (parent.type === "Property") return parent.value === at && TEXT_KEYS.has(nameOf(parent.key));
  if (parent.type === "JSXAttribute") return TEXT_ATTRIBUTES.has(parent.name.name);
  if (parent.type !== "JSXExpressionContainer") return false;
  const holder = parent.parent;
  return holder.type === "JSXAttribute"
    ? TEXT_ATTRIBUTES.has(holder.name.name)
    : holder.type === "JSXElement" || holder.type === "JSXFragment";
}

/** Whether the node is a word of the code, or a message for developers. */
function isCode(node) {
  const { parent } = node;
  if (/^(Import|Export|TS(?!AsExpression|SatisfiesExpression))/.test(parent.type)) return true;
  if (parent.type === "Property" && parent.key === node) return true;
  if (parent.type === "MemberExpression" || parent.type === "SwitchCase") return true;
  if (parent.type === "BinaryExpression" && parent.operator !== "+") return true;
  for (let at = node; at.parent; at = at.parent) {
    const above = at.parent;
    if (above.type === "JSXAttribute") return CODE_NAMES.has(above.name.name);
    if (above.type === "Property" && CODE_NAMES.has(nameOf(above.key))) return true;
    if (above.type === "NewExpression" || above.type === "CallExpression") {
      const { callee } = above;
      if (/Error$/.test(callee.name ?? "") || callee.object?.name === "console") return true;
    }
  }
  return false;
}

export const pageTexts = {
  meta: {
    type: "problem",
    schema: [],
    messages: {
      refused:
        "'{{text}}' is a text written into the page: put it in the module's text files, texts/, and ask for it there (ADR 0032).",
    },
  },
  create(context) {
    const file = context.filename.split(path.sep).join("/");
    if (!CHECKED.test(file) || NOT_CHECKED.test(file)) return {};

    function report(node, text) {
      const shortened = text.trim().replace(/\s+/g, " ").slice(0, 40);
      context.report({ node, messageId: "refused", data: { text: shortened } });
    }

    function check(node, text) {
      const written = text.replaceAll(PUT_IN, "");
      if (!LETTER.test(written) || isCode(node)) return;
      // A key such as `label` also names the classes of a label
      const classes = node.parent.type === "Property" && isClassNames(text);
      if ((shown(node) && !classes) || readsAsWords(text)) report(node, text);
    }

    return {
      JSXText: (node) => LETTER.test(node.value) && report(node, node.value),
      Literal: (node) => typeof node.value === "string" && check(node, node.value),
      TemplateLiteral: (node) =>
        check(node, node.quasis.map((quasi) => quasi.value.cooked ?? "").join(PUT_IN)),
    };
  },
};
