import { fileURLToPath, URL } from "node:url";
import { ESLint } from "eslint";
import { describe, expect, it } from "vitest";

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
const eslint = new ESLint({ cwd: path("../.."), overrideConfigFile: path("eslint.config.js") });

const PAGE = "tiles/news/frontend/src/index.tsx";

/** What lint says about the texts of this code in this file. */
async function messages(code, file = PAGE) {
  const [result] = await eslint.lintText(code, { filePath: path(`../../${file}`) });
  return result.messages.filter(({ ruleId }) => ruleId === "skali/page-texts");
}

/** Those of the lines, each a statement of its own, that lint refuses. */
async function refused(lines, file) {
  const found = await messages(lines.join("\n"), file);
  return [...new Set(found.map(({ line }) => lines[line - 1]))];
}

/** Each as the only element of a page. */
const jsx = (elements) => elements.map((element, at) => `export const e${at} = ${element};`);
/** Each as a constant. */
const constants = (values) => values.map((value, at) => `export const c${at} = ${value};`);

describe("text written into a page", () => {
  it("is refused in the page", async () => {
    const lines = jsx([
      "<p>Save</p>",
      '<p>{"save"}</p>',
      '<p>{done ? "saved" : null}</p>',
      '<p>{name || "nobody"}</p>',
      "<p>{`${count} left`}</p>",
    ]);
    expect(await refused(lines)).toEqual(lines);
  });

  it("is refused in the attributes a user reads or hears", async () => {
    const lines = jsx(
      ["label", "placeholder", "title", "alt", "aria-label", "aria-description"].map(
        (name) => `<input ${name}="search" />`,
      ),
    );
    expect(await refused(lines)).toEqual(lines);
  });

  it("is refused in the kit's text properties", async () => {
    const lines = jsx(
      [
        ...["lead", "description", "eyebrow", "badge", "status", "hint", "error"],
        ...["heading", "note", "detail", "confirmLabel", "empty"],
      ].map((name) => `<Part ${name}="open" />`),
    );
    const objects = constants(['{ label: "panel" }', '[{ title: "users" }]']);
    expect(await refused(lines)).toEqual(lines);
    expect(await refused(objects)).toEqual(objects);
  });

  it("is refused in a sentence or a word kept in a constant", async () => {
    const lines = constants([
      '"That user no longer exists."',
      '{ last_admin: "This is the last admin." }',
      "(team) => `${team} is no longer there.`",
      "(users) => `${users} users`",
      '"1 user"',
      '{ match: "Match" }',
      '() => "Admins only"',
      '() => "All logged-in users"',
      "(part) => `${part}: write # and six digits.`",
    ]);
    expect(await refused(lines)).toEqual(lines);
  });

  it("names ADR 0032", async () => {
    const [{ message }] = await messages("export const e = <p>Save</p>;");
    expect(message).toContain("ADR 0032");
  });

  it("is looked for in the panel app and the kit too", async () => {
    const lines = jsx(["<p>Save</p>"]);
    expect(await refused(lines, "frontend/ui/src/Page.tsx")).toEqual(lines);
    expect(await refused(lines, "frontend/kit/src/Part.tsx")).toEqual(lines);
  });
});

describe("what is no text of a page", () => {
  it("allows a text from a text file, and signs without letters", async () => {
    const lines = jsx([
      "<PageLayout title={newsTexts.title} lead={newsTexts.lead} />",
      "<p>{newsTexts.count(3)}</p>",
      "<p> · {count} + </p>",
      "<p>{`${first} ${last}`}</p>",
    ]);
    expect(await refused(lines)).toEqual([]);
  });

  it("allows class names and other words of the code", async () => {
    const lines = [
      ...jsx([
        '<p className="flex items-center gap-4" />',
        '<p className={open ? "block truncate" : "hidden"} />',
        '<a rel="noopener noreferrer" href="/admin/users" />',
        '<input type="search" name="text" autoComplete="new-password" />',
      ]),
      ...constants([
        '"text-primary-ink hover:bg-primary-tint"',
        '{ light: "border-border bg-surface" }',
        '"repeat(7, minmax(0, 1fr))"',
        '"last_admin"',
        '"POST"',
        '"en-GB"',
        '(event) => event.key === "Escape"',
        '(key) => { switch (key) { case "Enter": return 1; } return 0; }',
        '(headers) => headers["Authorization"]',
        '{ label: "text-muted", title: "text-on-hero/78" }',
        '(card) => card.closest("a, button, input")',
      ]),
      'export type Key = "Home" | "End";',
    ];
    expect(await refused(lines)).toEqual([]);
  });

  it("allows addresses", async () => {
    const lines = constants([
      '"https://club.example/a"',
      '"mailto:ann@club.example"',
      "(id) => `/admin/teams/${id}`",
      "(query) => `GET /events?${query}`",
    ]);
    expect(await refused(lines)).toEqual([]);
  });

  it("allows error messages for developers", async () => {
    const lines = constants([
      '() => { throw new Error("The panel was not loaded."); }',
      "() => { throw new TypeError(`no page for ${name} here`); }",
      '() => console.error("Could not read the panel")',
    ]);
    expect(await refused(lines)).toEqual([]);
  });

  it("is not looked for in a text file, a test or outside a frontend", async () => {
    const lines = constants(['"That user no longer exists."']);
    for (const file of [
      "tiles/news/frontend/src/texts/en.ts",
      "frontend/ui/src/texts/users/sv.ts",
      "frontend/kit/src/texts/sv.ts",
      "frontend/ui/src/page.test.ts",
      "frontend/client/src/index.ts",
    ]) {
      expect(await refused(lines, file)).toEqual([]);
    }
  });
});
