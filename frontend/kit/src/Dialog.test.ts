import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Dialog } from "./index";

const dialog = renderToStaticMarkup(h(Dialog, { title: "Alongword", onClose() {}, children: "x" }));

describe("Dialog", () => {
  it("is a dialog named by its title, with a button that closes it", () => {
    const [, id] = /<dialog[^>]*aria-labelledby="([^"]*)"/.exec(dialog) ?? [];
    expect([
      new RegExp(`<h2 id="${id}"[^>]*>Alongword</h2>`).test(dialog),
      />Close<\/span><\/button>/.test(dialog),
    ]).toEqual([true, true]);
  });

  it("fills the width of a phone, scrolls, and breaks a long word", () => {
    const [box] = /<dialog[^>]*>/.exec(dialog) ?? [""];
    expect(
      ["w-full", "max-w-full", "overflow-y-auto", "wrap-anywhere"].filter(
        (part) => !new RegExp(`[ "]${part}[ "]`).test(box),
      ),
    ).toEqual([]);
  });
});
