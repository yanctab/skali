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

  it("has only its own button, and no Cancel, when it only tells", () => {
    const dialog = renderToStaticMarkup(
      h(ConfirmDialog, {
        confirmLabel: "OK",
        informOnly: true,
        onConfirm() {},
        onCancel() {},
        children: "Nothing to send.",
      }),
    );
    const buttons = [...dialog.matchAll(/<button[^>]*>(?:<span>)?([^<]*)</g)].map((b) => b[1]);
    expect(buttons).toEqual(["OK"]);
  });
});
