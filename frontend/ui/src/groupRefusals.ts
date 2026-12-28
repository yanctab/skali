// Why the server refused something about a group, in words.

import { ApiError } from "@skali/client";
import { groupsTexts } from "./texts/groups";

/** By the server's reason. Asked when shown, so in the language in force. */
const refusals: Record<string, () => string> = {
  invalid_name: () => groupsTexts.invalidName,
  reserved_name: () => groupsTexts.reservedName,
  name_taken: () => groupsTexts.nameTaken,
  forbidden: () => groupsTexts.forbidden,
  cross_site: () => groupsTexts.crossSite,
};

/** `otherwise` is for a failure the server gives no account of. */
export function groupRefusal(error: unknown, otherwise: string): string {
  const refused = error instanceof ApiError ? error : null;
  // A group that is gone is refused without a reason
  if (refused?.status === 404) {
    return groupsTexts.groupGone;
  }
  const reason = refused?.reason;
  if (!reason) {
    return otherwise;
  }
  return refusals[reason]?.() ?? groupsTexts.refused(reason);
}
