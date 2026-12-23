// Why the server refused something about a user, in words.

import { ApiError } from "@skali/client";

export const userGone = "That user no longer exists.";

/** By the server's reason. */
const refusals: Record<string, string> = {
  email_taken: "There is already an account with that email.",
  last_admin: "This is the last active admin. Make another user an admin first.",
  own_account: "You cannot delete your own account. Another admin has to do it.",
  forbidden: "You are no longer allowed to manage users.",
  cross_site: "The server does not accept changes from this address.",
};

/** `otherwise` is for a failure the server gives no account of. */
export function userRefusal(error: unknown, otherwise: string): string {
  const refused = error instanceof ApiError ? error : null;
  // A user who is gone is refused without a reason
  if (refused?.status === 404) {
    return userGone;
  }
  const reason = refused?.reason;
  if (!reason) {
    return otherwise;
  }
  return refusals[reason] ?? `The server refused: ${reason}`;
}
