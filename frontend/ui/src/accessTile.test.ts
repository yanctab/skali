import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { AccessTile } from "./TileAccessPage";

function markup(enabled: boolean): string {
  const tile = {
    id: "news",
    module: "news",
    permission: null,
    title: "News",
    enabled,
    on_panel: true,
    rule: null,
    grants: [],
  };
  return renderToStaticMarkup(
    h(AccessTile, { tile, waiting: false, refusal: null, onTick: () => {} }),
  );
}

describe("a tile on the access page", () => {
  it("is a panel, with a badge when it is switched off", () => {
    const badge = />Switched off<\/span>/;
    expect(markup(true)).toContain("surface-light");
    expect(markup(false)).toMatch(badge);
    expect(markup(true)).not.toMatch(badge);
  });
});
