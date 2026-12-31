import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Checkbox, Select, Switch, TextArea, TextInput } from "./index";

/** The classes of the control itself, the first `input` or `select` of it. */
function classesOf(element: ReactElement): string[] {
  const markup = renderToStaticMarkup(element);
  return /<(?:input|select|textarea)\b[^>]*?class="([^"]*)"/
    .exec(markup)![1]
    .replaceAll("&amp;", "&")
    .split(" ");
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
      expect(classes).toContain("focus-visible:outline-3");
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

  it("gives the boxes to write or choose in the approved field look", () => {
    for (const control of [h(TextInput), h(Select), h(TextArea)]) {
      const classes = classesOf(control);
      for (const name of ["rounded-field", "border-field", "bg-surface", "min-h-11", "text-base"]) {
        expect(classes).toContain(name);
      }
    }
  });

  it("draws a field that cannot be written in as one, with no answer to the pointer", () => {
    const classes = classesOf(h(TextInput, { readOnly: true }));
    expect(classes).toContain("[&[readonly]]:bg-read-only");
    for (const name of classes.filter((name) => /hover:border-/.test(name))) {
      expect(name).toContain("not-[[readonly]]:");
    }
  });

  // A `<select>` knows no `readonly`: disabled is how a choice is only read
  it("draws a choice that cannot be made as a field that is read only", () => {
    expect(classesOf(h(Select, { disabled: true }))).toContain(
      "[&:is(select):disabled]:bg-read-only",
    );
  });

  it("puts a box or a switch on a row a finger high, its words beside its middle", () => {
    for (const control of [h(Checkbox, { label: "Tile" }), h(Switch, { label: "Switched on" })]) {
      const row = /^<label class="([^"]*)"/.exec(renderToStaticMarkup(control))![1];
      expect(row).toBe("flex min-h-11 items-center gap-2.5 font-medium");
    }
  });
});
