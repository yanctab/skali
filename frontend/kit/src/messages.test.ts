import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ConfirmDialog } from "./ConfirmDialog";
import { Message } from "./Message";
import { Note } from "./Note";

/** The classes of the radius and elevation in a part's markup. */
const form = (markup: string) => markup.match(/(?<![\w:-])(rounded|shadow)-[\w/-]+/g);

describe("messages and questions in the approved design", () => {
  it("show a message as an alert with an icon that says nothing", () => {
    const markup = renderToStaticMarkup(h(Message, null, "It failed."));
    expect(markup).toMatch(/^<p role="alert"[^>]*><svg aria-hidden="true".*It failed\./);
  });

  it("give a message the radius of a box", () => {
    expect(form(renderToStaticMarkup(h(Message, null, "x")))).toEqual(["rounded-box"]);
  });

  it("lay a note flat, with the hero under it only over an image", () => {
    const markup = renderToStaticMarkup(h(Note, null, "x"));
    expect(markup).not.toContain("tile-fill");
    expect(markup).toContain("bg-(--theme-glass-under)");
    expect(form(markup)).toEqual(["rounded-box"]);
  });

  it("give a question the radius and elevation of a panel", () => {
    const props = { confirmLabel: "Go", onConfirm: () => {}, onCancel: () => {}, children: "x" };
    const markup = renderToStaticMarkup(h(ConfirmDialog, props));
    expect(form(/^<dialog[^>]*>/.exec(markup)![0])).toEqual(["rounded-panel", "shadow-panel"]);
  });
});
