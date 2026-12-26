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

// The tiles that are on the kit; their folders are outside the app's
const tiles = import.meta.glob<string>(
  [
    "../../../tiles/{calendar,context,teams,hello}/frontend/src/**/*.tsx",
    // Still to be moved to the kit (#578): another change holds the file
    "!../../../tiles/calendar/frontend/src/EventList.tsx",
  ],
  {
    query: "?raw",
    import: "default",
    eager: true,
  },
);

/** The class names a source writes, without their variants. */
function classes(source: string): string[] {
  return source.split(/[\s"'`{}]+/).map((word) => word.split(/:(?![^[]*\])/).pop()!);
}

/** Every refused class the files write, each after the file's name. */
function ownLooks(files: Record<string, string>): string[] {
  return Object.entries(files).flatMap(([path, source]) =>
    classes(source)
      .filter((name) => refused.test(name))
      .map((name) => `${path}: ${name}`),
  );
}

describe("the panel app", () => {
  it("has no look of its own: it is the kit's", () => {
    expect(ownLooks(sources)).toEqual([]);
  });
});

describe("the calendar, context, teams and hello tiles", () => {
  it("have no look of their own: it is the kit's", () => {
    expect(Object.keys(tiles).length).toBeGreaterThan(20);
    expect(ownLooks(tiles)).toEqual([]);
  });
});
