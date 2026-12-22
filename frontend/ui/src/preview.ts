// What an admin sees with the edit view off: the panel without the tiles that
// are switched off and without the sections that leaves empty.

import type { Panel } from "@skali/client";

export function preview(panel: Panel): Panel {
  return {
    ...panel,
    sections: panel.sections
      .map((section) => ({ ...section, tiles: section.tiles.filter((tile) => tile.enabled) }))
      .filter((section) => section.tiles.length > 0),
  };
}
