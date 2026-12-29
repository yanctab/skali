import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { fieldClass } from "./control";
import { CopyField } from "./index";

describe("CopyField", () => {
  it("has a button as wide as the longer of its two words, which says only one", () => {
    const markup = renderToStaticMarkup(h(CopyField, { label: "Address", value: "x" }));
    // Both in one grid cell: the unseen one takes its room and is not read out
    expect(markup).toMatch(
      /<span class="\[grid-area:1\/1\]">Copy<\/span><span class="\[grid-area:1\/1\] invisible">Copied<\/span>/,
    );
  });

  it("shows its value in the look of a field", () => {
    const markup = renderToStaticMarkup(h(CopyField, { label: "Address", value: "x" }));
    const classes = /<input\b[^>]*?class="([^"]*)"/
      .exec(markup)![1]
      .replaceAll("&amp;", "&")
      .split(" ");
    for (const name of fieldClass.split(" ")) expect(classes).toContain(name);
  });
});
