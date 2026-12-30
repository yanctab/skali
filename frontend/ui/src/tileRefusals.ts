// Why the server refused a change to a tile, in words.

import { ApiError } from "@skali/client";
import { groupsTexts } from "./texts/groups";

/** Said of a tile that the build no longer has. Asked when shown, as the refusals are. */
export const tileGone = (): string => groupsTexts.tileGone;

/** By the server's reason. Asked when shown, so in the language in force. */
const refusals: Record<string, () => string> = {
  tile_not_public: () => groupsTexts.tileNotPublic,
  forbidden: () => groupsTexts.tilesForbidden,
  cross_site: () => groupsTexts.crossSite,
};

export function tileRefusal(error: unknown): string {
  const refused = error instanceof ApiError ? error : null;
  // A tile that is gone is refused without a reason
  if (refused?.status === 404) {
    return tileGone();
  }
  return refusals[refused?.reason ?? ""]?.() ?? groupsTexts.tileFailed;
}
