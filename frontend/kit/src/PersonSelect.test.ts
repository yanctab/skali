import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { PersonSelect } from "./index";
import { fitting, People } from "./PersonSelect";

const people = [
  { id: 1, name: "Bo Berg", detail: "Registered, added 4 Mar 2026" },
  { id: 2, name: "Bo  Berg", detail: "Active, added 9 May 2026" },
  { id: 3, name: "Anna Example", detail: "Invited, added 1 Jun 2026" },
];

/** The words of the markup, as one run. */
const words = (html: string) =>
  html
    .replace(/<[^>]+>/g, " ")
    .replace(/\s+/g, " ")
    .trim();

describe("PersonSelect", () => {
  it("keeps who has the typed name in theirs, ignoring case and extra spaces", () => {
    const ids = (typed: string) => fitting(people, typed).map((person) => person.id);
    expect([ids(" bo   berg "), ids("ann"), ids("zz"), ids("")]).toEqual([
      [1, 2],
      [3],
      [],
      [1, 2, 3],
    ]);
  });

  it("lists each with what tells them apart", () => {
    const html = renderToStaticMarkup(h(People, { found: people.slice(0, 2), onPick() {} }));
    expect(words(html)).toBe(
      "Bo Berg Registered, added 4 Mar 2026 Bo Berg Active, added 9 May 2026",
    );
  });

  it("says under the field who is picked", () => {
    const html = renderToStaticMarkup(
      h(PersonSelect, {
        label: "Coach",
        people,
        value: "Bo  Berg",
        picked: 2,
        onChange() {},
      }),
    );
    expect(words(html)).toContain("Active, added 9 May 2026");
  });
});
