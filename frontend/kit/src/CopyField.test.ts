import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { CopyField } from "./index";

describe("CopyField", () => {
  it("has a button as wide as the longer of its two words, which says only one", () => {
    const markup = renderToStaticMarkup(h(CopyField, { label: "Address", value: "x" }));
    // Both in one grid cell: the unseen one takes its room and is not read out
    expect(markup).toMatch(
      /<span class="\[grid-area:1\/1\]">Copy<\/span><span class="\[grid-area:1\/1\] invisible">Copied<\/span>/,
    );
  });
});
