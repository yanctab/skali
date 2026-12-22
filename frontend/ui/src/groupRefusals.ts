// Why the server refused something about a group, in words.

import { ApiError } from "@skali/client";

export const groupGone = "That group no longer exists.";

/** By the server's reason. */
const refusals: Record<string, string> = {
  invalid_name:
    "A group name is lowercase letters (a-z) and digits, with single hyphens between, such as board.",
  reserved_name: "That name is reserved. Choose another.",
  name_taken: "There is already a group with that name.",
  forbidden: "You are no longer allowed to manage groups.",
  cross_site: "The server does not accept changes from this address.",
};

/** `otherwise` is for a failure the server gives no account of. */
export function groupRefusal(error: unknown, otherwise: string): string {
  const refused = error instanceof ApiError ? error : null;
  // A group that is gone is refused without a reason
  if (refused?.status === 404) {
    return groupGone;
  }
  const reason = refused?.reason;
  if (!reason) {
    return otherwise;
  }
  return refusals[reason] ?? `The server refused: ${reason}`;
}
