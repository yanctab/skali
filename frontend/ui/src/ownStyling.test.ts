import { describe, expect, it } from "vitest";

// What the approved design (PRD #568) leaves to the kit: radius, shadow, font
// family, type size, arbitrary spacing and size, effects and motion
const refused =
  /^(rounded|shadow|inset-shadow|drop-shadow)(-.+)?$|^font-(sans|serif|mono|display|body|\[.*)$|^text-(xs|sm|base|lg|[2-9]?xl|\[.*)(\/.+)?$|^(leading|tracking|backdrop|blur|bg-linear|bg-radial|bg-gradient|transition|duration|ease|animate)(-.+)?$|^-?([pm][trblxy]?|gap(-[xy])?|space-[xy]|w|h|size|min-[wh]|max-[wh]|inset(-[xy])?|top|right|bottom|left)-\[.*$/;

const sources = import.meta.glob<string>(["./**/*.tsx", "!**/*.test.*"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** The class names a source writes, without their variants. */
function classes(source: string): string[] {
  return source.split(/[\s"'`{}]+/).map((word) => word.split(/:(?![^[]*\])/).pop()!);
}

describe("the panel app", () => {
  it("has no look of its own: it is the kit's", () => {
    const own = Object.entries(sources).flatMap(([path, source]) =>
      classes(source)
        .filter((name) => refused.test(name))
        .map((name) => `${path}: ${name}`),
    );
    expect(own).toEqual([]);
  });
});
