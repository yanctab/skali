import type { UserSummary } from "@skali/client";
import { usersTexts } from "./texts/users";
import { who } from "./userQuery";

/** What is asked before a user is deleted: it names only what the user has. */
export function deleteQuestion(user: UserSummary): string {
  // No address and no logins (ADR 0037)
  if (user.status === "registered") return usersTexts.deleteRegisteredQuestion(who(user));
  // An address, and never a password to log in with: invited, or disabled while invited
  if (!user.has_password) return usersTexts.deleteInvitedQuestion(who(user));
  return usersTexts.deleteQuestion(who(user));
}
