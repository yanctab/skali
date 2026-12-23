// Why the server refused a change to a tile, in words.

import { ApiError } from "@skali/client";

export const tileGone = "That tile no longer exists.";

/** By the server's reason. */
const refusals: Record<string, string> = {
  tile_not_public: "This tile cannot be given to the public.",
  forbidden: "You are no longer allowed to change tiles.",
  cross_site: "The server does not accept changes from this address.",
};

export function tileRefusal(error: unknown): string {
  const refused = error instanceof ApiError ? error : null;
  // A tile or a section that is gone is refused without a reason
  if (refused?.status === 404) {
    return "That tile or section no longer exists.";
  }
  return refusals[refused?.reason ?? ""] ?? "Could not change the tile. Try again.";
}
