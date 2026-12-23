// A page's colours are the theme's role colours and what is derived from them
// (ADR 0019, section 5). Text is read, so only the written forms of a colour
// are known: hex values, colour functions, colour names and Tailwind's palette.
import path from "node:path";

const CHECKED = /\/(tiles\/[^/]+\/frontend|frontend\/ui)\//;
// The files that define the theme, its defaults, presets and derivation, and
// their tests: the colour values are written there
const THEME_FILES =
  /\/frontend\/ui\/src\/((theme|themeVars)(\.test)?|(themeDraft|themeFirst)\.test)\.ts$/;

const PALETTE =
  "slate|gray|zinc|neutral|stone|mauve|olive|mist|taupe|red|orange|amber|yellow|lime|green|" +
  "emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose";
const UTILITY =
  "bg|text|border(?:-[xytrblse])?|ring(?:-offset)?|inset-ring|outline|fill|stroke|from|via|to|" +
  "(?:inset-|drop-|text-)?shadow|decoration|divide|accent|caret|placeholder";
const NAMES =
  "aliceblue|antiquewhite|aqua|aquamarine|azure|beige|bisque|black|blanchedalmond|blue|" +
  "blueviolet|brown|burlywood|cadetblue|chartreuse|chocolate|coral|cornflowerblue|cornsilk|" +
  "crimson|cyan|darkblue|darkcyan|darkgoldenrod|darkgray|darkgreen|darkgrey|darkkhaki|" +
  "darkmagenta|darkolivegreen|darkorange|darkorchid|darkred|darksalmon|darkseagreen|" +
  "darkslateblue|darkslategray|darkslategrey|darkturquoise|darkviolet|deeppink|deepskyblue|" +
  "dimgray|dimgrey|dodgerblue|firebrick|floralwhite|forestgreen|fuchsia|gainsboro|ghostwhite|" +
  "gold|goldenrod|gray|green|greenyellow|grey|honeydew|hotpink|indianred|indigo|ivory|khaki|" +
  "lavender|lavenderblush|lawngreen|lemonchiffon|lightblue|lightcoral|lightcyan|" +
  "lightgoldenrodyellow|lightgray|lightgreen|lightgrey|lightpink|lightsalmon|lightseagreen|" +
  "lightskyblue|lightslategray|lightslategrey|lightsteelblue|lightyellow|lime|limegreen|linen|" +
  "magenta|maroon|mediumaquamarine|mediumblue|mediumorchid|mediumpurple|mediumseagreen|" +
  "mediumslateblue|mediumspringgreen|mediumturquoise|mediumvioletred|midnightblue|mintcream|" +
  "mistyrose|moccasin|navajowhite|navy|oldlace|olive|olivedrab|orange|orangered|orchid|" +
  "palegoldenrod|palegreen|paleturquoise|palevioletred|papayawhip|peachpuff|peru|pink|plum|" +
  "powderblue|purple|rebeccapurple|red|rosybrown|royalblue|saddlebrown|salmon|sandybrown|" +
  "seagreen|seashell|sienna|silver|skyblue|slateblue|slategray|slategrey|snow|springgreen|" +
  "steelblue|tan|teal|thistle|tomato|turquoise|violet|wheat|white|whitesmoke|yellow|yellowgreen";

// Anywhere in a string: a class, a style, an attribute or a constant
const ANYWHERE = [
  // A hex value
  /#(?:[0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{3,4})(?![0-9a-z-])/i,
  // A colour function, unless it works on a theme variable
  /(?<![a-z0-9-])(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\((?![\s_]*(?:from[\s_]+)?var\(--theme-)[^)]*\)?/i,
  // A class of Tailwind's own palette, or its variable
  new RegExp(`(?<![\\w-])(?:${UTILITY})-(?:(?:${PALETTE})-\\d{2,3}|white|black)(?![\\w-])`),
  new RegExp(`--color-(?:(?:${PALETTE})-\\d{2,3}|white|black)(?![\\w-])`),
];
const NAME = new RegExp(`(?<![a-z0-9-])(?:${NAMES})(?![a-z0-9(-])`, "i");
// The brackets of an arbitrary value or property: bg-[…], [color:…]
const BRACKETS = /(?<=-)\[[^\]]*\]|\[[a-z-]+:[^\]]*\]/gi;
// The keys and attributes whose value is a colour
const COLOUR_KEY = /(color|^background|^fill|^stroke)$/i;
// A link to a place on a page looks like a hex value
const LINK = /^(href|to)$/;

/** The colour name in a CSS value, not counting what names variables and files. */
function named(value) {
  return NAME.exec(value.replace(/var\([^)]*\)|url\([^)]*\)/g, "").replaceAll("_", " "))?.[0];
}

/** Whether the node is written in a style, or as the value of a colour. */
function takesColour(node) {
  for (let at = node; at.parent; at = at.parent) {
    const { parent } = at;
    if (parent.type === "JSXAttribute") {
      return parent.name.name === "style" || COLOUR_KEY.test(parent.name.name);
    }
    if (parent.type === "Property" && parent.value === at) {
      if (COLOUR_KEY.test(parent.key.name ?? parent.key.value)) return true;
    }
  }
  return false;
}

/** The first hard-coded colour of the string that the node writes. */
function colourIn(node, text) {
  for (const pattern of ANYWHERE) {
    const match = pattern.exec(text);
    if (match) return match[0];
  }
  for (const [bracket] of text.matchAll(BRACKETS)) {
    const name = named(bracket);
    if (name) return name;
  }
  return takesColour(node) ? named(text) : undefined;
}

export const themeColours = {
  meta: {
    type: "problem",
    schema: [],
    messages: {
      refused:
        "'{{colour}}' is a hard-coded colour: use a theme role colour, such as bg-accent, or var(--theme-…) (ADR 0019).",
    },
  },
  create(context) {
    const file = context.filename.split(path.sep).join("/");
    if (!CHECKED.test(file) || THEME_FILES.test(file)) return {};

    function check(node, text) {
      if (node.parent?.type === "JSXAttribute" && LINK.test(node.parent.name.name)) return;
      const colour = colourIn(node, text);
      if (colour) context.report({ node, messageId: "refused", data: { colour } });
    }

    return {
      Literal: (node) => typeof node.value === "string" && check(node, node.value),
      TemplateElement: (node) => check(node, node.value.raw),
    };
  },
};
