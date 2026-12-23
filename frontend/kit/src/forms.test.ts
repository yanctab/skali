import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Checkbox, Select, Switch, TextInput } from "./index";

/** The classes of the control itself, the first `input` or `select` of it. */
function classesOf(element: ReactElement): string[] {
  const markup = renderToStaticMarkup(element);
  return /<(?:input|select)\b[^>]*?class="([^"]*)"/.exec(markup)![1].split(" ");
}

describe("form controls", () => {
  it("show the focus ring, answer the pointer and mark what is invalid", () => {
    const controls = [
      h(TextInput),
      h(Select),
      h(Checkbox, { label: "Tile" }),
      h(Switch, { label: "Switched on" }),
    ];
    for (const control of controls) {
      const classes = classesOf(control);
      expect(classes).toContain("focus-visible:outline-2");
      expect(classes).toContain("aria-invalid:border-danger");
      const hover = classes.filter((name) => /hover:border-/.test(name));
      expect(hover).not.toEqual([]);
      for (const name of hover) {
        // Through the guarded variant, and never over the error
        expect(name).toMatch(/(^|:)hover:/);
        expect(name).toContain("not-aria-invalid:");
      }
    }
  });

  it("makes a Select as high as a TextInput", () => {
    const height = (control: ReactElement) =>
      classesOf(control).filter((name) => /^(min-)?h-/.test(name));
    expect(height(h(Select))).toEqual(height(h(TextInput)));
    // Said outright: the browser gives a `<select>` less than its padding and line ask for
    expect(height(h(Select))).not.toEqual([]);
  });
});
