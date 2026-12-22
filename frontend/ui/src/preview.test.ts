import type { PanelTile } from "@skali/client";
import { expect, test } from "vitest";
import { preview } from "./preview";

function tile(id: string, enabled: boolean): PanelTile {
  return {
    id,
    module: id,
    title: id,
    description: "",
    icon: "hand",
    route: `/${id}`,
    state: "available",
    enabled,
    section: null,
  };
}

test("the preview drops switched-off tiles and the sections left empty", () => {
  const panel = {
    admin: true,
    sections: [
      { id: null, title: null, tiles: [tile("old", false)] },
      { id: 1, title: "AI", tiles: [tile("chat", true), tile("draft", false)] },
      { id: 2, title: "Archive", tiles: [tile("minutes", false)] },
      { id: 3, title: "Coming", tiles: [] },
    ],
  };

  expect(preview(panel)).toEqual({
    admin: true,
    sections: [{ id: 1, title: "AI", tiles: [tile("chat", true)] }],
  });
});
