// A page's radius, shadows, fonts, type sizes, spacing and motion are the kit's
// (ADR 0019, PRD #568): a page lays kit parts out and has no look of its own.
// Text is read, so only the written forms of a class or a style are known.
import path from "node:path";
import { CHECKED, THEME_FILES } from "./themeFiles.js";

// Tailwind classes, without their variants
const REFUSED = [
  // A radius and a shadow
  /^(rounded|shadow|inset-shadow|drop-shadow)(-.+)?$/,
  // A font family. font-[600] and font-semibold are weights
  /^font-(sans|serif|mono|display|body|hand|wordmark)$|^font-(\[(?!\d+\])|\((?!(font-)?weight:))/,
  // A type size: Tailwind's own scale or an arbitrary one. text-[var(--theme-…)]
  // is a colour, and a named token of the theme, such as text-row-lead, is fine
  /^text-(xs|sm|base|lg|([2-9])?xl)(\/.+)?$|^text-\[(\d|\.\d|calc\(|clamp\(|min\(|max\(|length:)|^text-\(length:/,
  /^-?(leading|tracking)-./,
  // An arbitrary spacing or size
  /^-?([pm][trblxyse]?|gap(-[xy])?|space-[xy]|w|h|size|basis|(min|max)-[wh]|inset(-[xy])?|top|right|bottom|left|start|end)-[[(]/,
  // Effects and motion
  /^(backdrop|duration|ease|animate|bg-linear|bg-radial|bg-gradient)-.|^-bg-linear-/,
  /^(blur|transition)(-.+)?$|^bg-radial$/,
];
// Refused only where the element is moved under the pointer
const MOVE = /^-?translate-/;
// Classes that are also words of English
const WORD = /^(rounded|shadow|blur|transition)$/;
// A capital letter or the punctuation of a sentence: text that people read
const PROSE = /(^|\s)[A-Z][a-z]*(\s|$|[.,:?!])|[a-z][.,?!](\s|$)/;
// A test draws no page, and names the kit's classes to say what they are
const TEST_FILE = /\.test\.tsx?$/;
const STYLE_KEY = /^(border[A-Za-z]*Radius|boxShadow|fontFamily)$/;

/** The variants of a class and the class itself, without the ! that forces it. */
function parts(word) {
  // A colon inside brackets belongs to the value
  const variants = word.split(/:(?![^[(]*[\])])/);
  return { name: variants.pop().replace(/^!|!$/g, ""), variants };
}

/** The first class of the text that gives the page a look of its own. */
function lookIn(text, isClassName) {
  const prose = !isClassName && PROSE.test(text);
  return text.split(/\s+/).find((word) => {
    const { name, variants } = parts(word);
    if (prose && WORD.test(word)) return false;
    if (MOVE.test(name)) return variants.some((variant) => variant.includes("hover"));
    return REFUSED.some((pattern) => pattern.test(name));
  });
}

export const themeStyles = {
  meta: {
    type: "problem",
    schema: [],
    messages: {
      refused:
        "'{{look}}' is a look of the page's own: use a part of the kit, or add the look to the kit (frontend/kit/README.md, ADR 0019).",
    },
  },
  create(context) {
    const file = context.filename.split(path.sep).join("/");
    if (!CHECKED.test(file) || THEME_FILES.test(file) || TEST_FILE.test(file)) return {};

    function report(node, look) {
      context.report({ node, messageId: "refused", data: { look } });
    }

    function check(node, text) {
      const look = lookIn(
        text,
        node.parent?.type === "JSXAttribute" && node.parent.name.name === "className",
      );
      if (look) report(node, look);
    }

    return {
      Literal: (node) => typeof node.value === "string" && check(node, node.value),
      TemplateElement: (node) => check(node, node.value.raw),
      // A style, written in the element or in an object of its own
      "ObjectExpression > Property": (node) => {
        const key = node.key.name ?? node.key.value;
        if (STYLE_KEY.test(key)) report(node, key);
      },
    };
  },
};
