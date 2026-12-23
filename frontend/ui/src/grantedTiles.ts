import type { AdminTile } from "@skali/client";

/** The tiles granted to the group by name, in the given order. */
export function grantedTiles(tiles: AdminTile[], groupName: string): AdminTile[] {
  return tiles.filter((tile) =>
    tile.grants.some(
      (grant) => typeof grant === "object" && "group" in grant && grant.group === groupName,
    ),
  );
}
