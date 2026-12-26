import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ConfirmDialog } from "./ConfirmDialog";

describe("ConfirmDialog", () => {
  // The question often names what someone wrote, which may be one long word
  it("breaks a word in its question that is wider than the dialog", () => {
    const dialog = renderToStaticMarkup(
      h(ConfirmDialog, { confirmLabel: "Delete", onConfirm() {}, onCancel() {}, children: "x" }),
    );
    expect(dialog).toMatch(/<p class="[^"]*\bwrap-anywhere\b[^"]*">x<\/p>/);
  });
});
