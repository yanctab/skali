import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { AdminTop } from "./PanelPage";

const top = (editing: boolean, unread = false) =>
  renderToStaticMarkup(h(AdminTop, { editing, unread, onDone: () => {} }));

describe("the top of an admin's panel", () => {
  it("says while edit view is on what a click does, with Done to turn it off", () => {
    expect(top(true)).toMatch(
      /Editing: click a tile to change who may use it<.*<button[^>]*>.*Done.*<\/button>/,
    );
  });

  it("has the admin's-view note while edit view is off, and no bar", () => {
    const markup = top(false);
    expect(markup).toContain("This is your view as an admin");
    expect(markup).not.toContain("Editing:");
  });

  it("says when who may use the tiles could not be read, and only then", () => {
    const words = "Who may use each tile could not be read";
    expect([top(true, true).includes(words), top(true).includes(words)]).toEqual([true, false]);
  });

  it("has no Edit switch", () => {
    expect(top(true) + top(false)).not.toContain('role="switch"');
  });
});
