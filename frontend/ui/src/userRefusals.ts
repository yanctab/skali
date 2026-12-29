// Why the server refused something about a user, in words.

import { ApiError } from "@skali/client";
import { usersTexts } from "./texts/users";

export const userGone = () => usersTexts.userGone;

/** By the server's reason. */
const refusals: Record<string, () => string> = {
  email_taken: () => usersTexts.emailTaken,
  name_required: () => usersTexts.nameRequired,
  invalid_email: () => usersTexts.invalidEmail,
  address_fixed: () => usersTexts.addressFixed,
  admin_needs_address: () => usersTexts.adminNeedsAddress,
  registered: () => usersTexts.isRegistered,
  last_admin: () => usersTexts.lastAdmin,
  own_account: () => usersTexts.ownAccount,
  forbidden: () => usersTexts.forbidden,
  cross_site: () => usersTexts.crossSite,
};

/** `otherwise` is for a failure the server gives no account of. */
export function userRefusal(error: unknown, otherwise: string): string {
  const refused = error instanceof ApiError ? error : null;
  // A user who is gone is refused without a reason
  if (refused?.status === 404) {
    return userGone();
  }
  const reason = refused?.reason;
  if (reason === "module_failed" && refused?.module) {
    return usersTexts.moduleFailed(refused.module);
  }
  if (!reason) {
    return otherwise;
  }
  return refusals[reason]?.() ?? usersTexts.refused(reason);
}
