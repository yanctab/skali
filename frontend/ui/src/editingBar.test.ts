import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { AdminTop } from "./PanelPage";

const top = (editing: boolean) => renderToStaticMarkup(h(AdminTop, { editing, onDone: () => {} }));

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

  it("has no Edit switch", () => {
    expect(top(true) + top(false)).not.toContain('role="switch"');
  });
});
